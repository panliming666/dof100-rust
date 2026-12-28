#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_entry::validate_ordinary_entry_character_with_switch,
    town_movement::{
        self, RememberBoundary, ResumeAuthority, TownMovementContext, TownMovementRuntime, resume,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
#[path = "support/town_resume_source.rs"]
mod town_resume_source;
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn runtime(value: &Value) -> TownMovementRuntime {
    serde_json::from_value(value.clone()).unwrap()
}
fn same_row(actual: &CharacterRecord, expected: &Value) {
    let mut expected = row(expected);
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(*actual, expected);
}
fn database() -> String {
    let name = std::env::var("RUST_RESUME_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_resume_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
fn physical(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn snapshot(case: &Value) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        revision: case["BeforeRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        globals: case["BeforeWorld"].clone(),
        characters: serde_json::from_value(case["Characters"].clone()).unwrap(),
    }
}
fn seed(sql: &mut Conn, case: &Value) {
    sql.query_drop("DROP TRIGGER IF EXISTS resume_movement_fault")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>serde_json::to_string(&account).unwrap()},
    )
    .unwrap();
    for (ordinal, role) in case["Characters"].as_array().unwrap().iter().enumerate() {
        let role = row(role);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>role.id,"owner"=>&role.account_id,"slot"=>role.slot,"name"=>&role.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(&role).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:world WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"world"=>case["BeforeWorld"].to_string()}).unwrap();
}
fn source() -> Value {
    town_resume_source::component("TownResumeMovement")
}
fn policy(case: &Value) -> resume::Policy {
    resume::Policy {
        channel_type: case["ChannelType"].as_u64().unwrap() as u8,
        special_run_kind: case["SpecialRunKind"].as_i64().unwrap() as i32,
        blade_restricted: case["BladeRestricted"].as_bool().unwrap(),
    }
}
#[test]
#[ignore = "actual Source C4/movement/held packets and SQL publication checkpoints; GitHub Actions only"]
fn actual_csharp_town_resume_movement_admission_and_publication_boundaries() {
    let source = source();
    let catalog = resume::TownResumeCatalog::from_source_json(
        &serde_json::to_vec(&source["Metadata"]).unwrap(),
    )
    .unwrap();
    let admissions = source["AdmissionCases"].as_array().unwrap();
    assert_eq!(admissions.len(), 7);
    for case in admissions {
        validate_ordinary_entry_character_with_switch(&row(&case["RowBefore"])).unwrap();
        validate_ordinary_entry_character_with_switch(&row(&case["SelectedAfter"])).unwrap();
        assert!(!case["Frames"].as_array().unwrap().is_empty());
        assert_eq!(
            serde_json::to_value(resume::read(&row(&case["SelectedAfter"]))).unwrap(),
            case["LastRead"]
        );
    }
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("resume movement fixture {error:?}"),
    };
    let mut db = sql();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let (mut before_scene, mut after_scene, mut frames, mut transport_failures) = (0, 0, 0, 0);
    for case in cases {
        seed(&mut db, case);
        let selected = row(&case["SelectedBefore"]);
        let before = runtime(&case["BeforeRuntime"]);
        let snapshot = snapshot(case);
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let context = TownMovementContext {
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            tick: case["Tick"].as_i64().unwrap(),
            runtime: &before,
        };
        let authority = ResumeAuthority {
            catalog: &catalog,
            policy: policy(case),
        };
        let plan = if case["Held"] == true {
            town_movement::poll_held_with_resume(Some(&selected), &context, authority)
        } else {
            town_movement::plan_with_resume(
                Some(&snapshot),
                Some(&selected),
                case["Opcode"].as_u64().unwrap() as u16,
                &body,
                &context,
                authority,
            )
        }
        .unwrap();
        let state = resume::State {
            snapshot,
            selected: Some(selected.clone()),
            runtime: resume::Runtime {
                phase: before.location.phase.clone(),
                position: resume::Position {
                    town: before.location.town,
                    area: before.location.area,
                    x: before.location.x,
                    y: before.location.y,
                    dir: before.location.dir,
                },
                in_login_room: before.in_login_room,
                seria_entry_town: before.seria_entry_town,
            },
        };
        if case["SqlFault"] == true {
            db.query_drop("CREATE TRIGGER resume_movement_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='resume movement source rollback proof'").unwrap();
        }
        let boundary = plan.remember.as_ref().map(|transition| transition.boundary);
        if boundary == Some(RememberBoundary::BeforeScene) {
            before_scene += 1;
        }
        let expected_frames = case["Frames"].as_array().unwrap();
        let published = case["Published"].as_array().unwrap();
        let transport_failure = !case["FailedPublishOpcode"].is_null();
        if transport_failure {
            transport_failures += 1;
            assert_eq!(case["TransportException"], "System.IO.IOException");
            assert_eq!(case["FailedWrites"], 1);
            assert_eq!(plan.movement.packets.len(), 2);
            assert!(expected_frames.len() < plan.movement.packets.len());
            assert_eq!(
                plan.movement.packets[expected_frames.len()].opcode,
                case["FailedPublishOpcode"].as_u64().unwrap() as u16
            );
        } else {
            assert_eq!(
                plan.movement.packets.len(),
                expected_frames.len(),
                "{}",
                case["Name"]
            );
        }
        assert_eq!(published.len(), expected_frames.len());
        let mut observed = 0;
        let execution = town_movement::execute_with_resume(
            &store,
            authority,
            state,
            plan,
            context.current_owner,
            context.now,
            |packet, scene, state| {
                if case["FailedPublishOpcode"].as_u64() == Some(u64::from(packet.opcode)) {
                    return Err(StoreError::Unavailable);
                }
                let expected = &expected_frames[observed];
                let checkpoint = &published[observed];
                let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
                let wire = encode_native_server_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    u16::from_le_bytes(expected[11..13].try_into().unwrap()),
                    &packet.body,
                    packet.compressed,
                )
                .unwrap();
                assert_eq!(wire, expected, "{}", case["Name"]);
                assert_eq!(
                    runtime(&checkpoint["State"]["Runtime"]),
                    *scene,
                    "source volatile publication checkpoint {}",
                    case["Name"]
                );
                same_row(
                    state.selected.as_ref().unwrap(),
                    &checkpoint["State"]["Selected"],
                );
                same_row(
                    &physical(&mut db, selected.id),
                    &checkpoint["State"]["PhysicalRow"],
                );
                assert_eq!(
                    store.world_revision().unwrap(),
                    checkpoint["State"]["Revision"].as_i64().unwrap()
                );
                assert_eq!(store.world_globals().unwrap(), checkpoint["State"]["World"]);
                frames += 1;
                observed += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(observed, expected_frames.len());
        assert_eq!(execution.packets_written, expected_frames.len());
        assert_eq!(execution.publish_error.is_some(), transport_failure);
        if case["Variant"] == 17 {
            assert_eq!(case["Opcode"], 36);
            assert_eq!(case["FailedPublishOpcode"], 24);
            assert_eq!(expected_frames.len(), 1);
            assert_eq!(boundary, Some(RememberBoundary::BeforeScene));
            assert_eq!(
                store.world_revision().unwrap(),
                case["BeforeRevision"].as_i64().unwrap() + 1
            );
        }
        if boundary == Some(RememberBoundary::AfterScene) && !transport_failure {
            after_scene += 1;
        }
        if case["SqlFault"] == true || case["Stale"] == true {
            assert_eq!(
                execution.remember_outcome,
                Some(resume::RememberOutcome::WriteConflict)
            );
        }
        db.query_drop("DROP TRIGGER IF EXISTS resume_movement_fault")
            .unwrap();
        assert_eq!(
            execution.runtime,
            runtime(&case["AfterRuntime"]),
            "{}",
            case["Name"]
        );
        same_row(
            execution.state.selected.as_ref().unwrap(),
            &case["SelectedAfter"],
        );
        same_row(&physical(&mut db, selected.id), &case["PhysicalAfterRow"]);
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterWorld"]);
        // Unknown pairs remain outside production admission even if the saved
        // object is malformed. No new arbitrary town/area travel is admitted.
        let mut unknown = before.clone();
        unknown.location.town = u32::MAX;
        unknown.location.area = 99;
        let context = TownMovementContext {
            runtime: &unknown,
            ..context
        };
        assert!(
            town_movement::plan_with_resume(
                None,
                Some(&selected),
                35,
                &[0; 7],
                &context,
                authority
            )
            .is_err()
        );
    }
    assert_eq!((before_scene, after_scene), (9, 3));
    assert_eq!((frames, transport_failures), (22, 4));
    // Source's full public table is the authority; the old 38-only paths retain
    // their previous opt-in boundary until the host explicitly chooses resume.
    assert!(catalog.contains_public_region(39, 0));
    assert!(!catalog.contains_public_region(38, 0));
    assert!(!catalog.contains_public_region(35, 0));
    assert!(!catalog.contains_public_region(u32::MAX, 0));
    assert_eq!(source["Metadata"]["Regions"].as_array().unwrap().len(), 92);
    println!(
        "RUST_TOWN_RESUME_MOVEMENT_SOURCE_PASS cases=18 admission=7 frames={frames} transport-failures={transport_failures} before-scene={before_scene} after-scene={after_scene} physical-selected=separate source=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
}

/// Real TCP host regression, using Source's actual C35/C36 responses and
/// independently captured C7/leave SQL observations from the focused oracle.
/// The setup comes from Source's physical row; the host must authenticate,
/// select, move, persist, drop and reconnect through its own production entry.
#[test]
#[ignore = "actual native HTTP/TCP and isolated MySQL; GitHub Actions only"]
fn actual_native_host_town_resume_roster_and_reconnect() {
    use dof100_native_host::{
        auth::{AuthService, PendingLogins},
        auth_http::{AuthHttpServer, HostClock},
        game::{NativeGameConfig, NativeGameServer},
    };
    use std::{
        io::{self, Read, Write},
        net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicI64, AtomicU64, Ordering},
        },
        time::{Duration, Instant},
    };

    struct Clock {
        unix: u64,
        tick: AtomicI64,
        wall_reads: AtomicU64,
    }
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            self.wall_reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.unix)
        }
        fn monotonic_millis(&self) -> io::Result<i64> {
            Ok(self.tick.load(Ordering::SeqCst))
        }
    }

    impl Clock {
        fn await_idle(&self) {
            // The C637 reply is emitted before common post-dispatch. At least
            // one further wall-clock read with no client packet guarantees the
            // host has reached its idle-loop boundary. Even if that first read
            // races our observation, another bounded idle peek follows.
            let before = self.wall_reads.load(Ordering::SeqCst);
            let deadline = Instant::now() + Duration::from_secs(3);
            while self.wall_reads.load(Ordering::SeqCst) == before {
                assert!(Instant::now() < deadline, "idle boundary not reached");
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    struct Client {
        stream: TcpStream,
        outbound: u16,
        inbound: u16,
    }
    impl Client {
        fn frame(&mut self) -> Vec<u8> {
            let mut header = [0; 16];
            self.stream.read_exact(&mut header).unwrap();
            let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
            assert!((16..=1_048_576).contains(&size));
            let mut data = vec![0; size];
            data[..16].copy_from_slice(&header);
            self.stream.read_exact(&mut data[16..]).unwrap();
            if data[15] == 1 {
                assert_eq!(&data[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
            } else {
                assert_eq!(
                    u16::from_le_bytes(data[11..13].try_into().unwrap()),
                    self.inbound
                );
                self.inbound = self.inbound.wrapping_add(1);
                assert_eq!(
                    u32::from_le_bytes(data[7..11].try_into().unwrap()),
                    dof100_wire::checksum(&data[11..])
                );
            }
            data
        }
        fn send(&mut self, opcode: u16, body: &[u8]) {
            let mut packet = vec![1];
            packet.extend_from_slice(&opcode.to_le_bytes());
            packet.extend_from_slice(&(13u32 + body.len() as u32).to_le_bytes());
            packet.extend_from_slice(&[0; 4]);
            packet.extend_from_slice(&self.outbound.to_le_bytes());
            self.outbound = self.outbound.wrapping_add(1);
            packet.extend_from_slice(body);
            let checksum = dof100_wire::checksum(&packet[11..]);
            packet[7..11].copy_from_slice(&checksum.to_le_bytes());
            self.stream.write_all(&packet).unwrap();
        }
        fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
            self.send(opcode, body);
            // C637 is an actual native dispatcher barrier; after its reply
            // the previous command's common post-dispatch already completed.
            self.send(637, &[]);
            let mut packets = Vec::new();
            for _ in 0..512 {
                let frame = self.frame();
                if frame[0] == 1 && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 637 {
                    return packets;
                }
                packets.push(frame);
            }
            panic!("missing C637 native barrier");
        }
        fn select(&mut self) {
            let frames = self.exchange(4, &[0, 0]);
            let ack = frames
                .iter()
                .find(|f| f[0] == 1 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 4)
                .expect("actual C4 acknowledgement");
            assert_eq!(ack[16], 1, "actual selected role was not admitted");
            assert!(
                frames
                    .iter()
                    .any(|f| f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 23)
            );
        }
    }
    fn connect(auth: SocketAddr, game: SocketAddr) -> Client {
        let mut http = TcpStream::connect(auth).unwrap();
        http.set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        let body = serde_json::to_vec(&serde_json::json!({"account":"tcp_account","password":synthetic_fixture::login_secret(),"mac":"aabbccddee10"})).unwrap();
        write!(
            http,
            "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        http.write_all(&body).unwrap();
        let mut reply = Vec::new();
        http.read_to_end(&mut reply).unwrap();
        assert!(
            reply.starts_with(b"HTTP/1.1 200 "),
            "actual native login rejected"
        );

        let stream = TcpStream::connect(game).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.set_nodelay(true).unwrap();
        let mut client = Client {
            stream,
            outbound: 0,
            inbound: 0,
        };
        assert_eq!(client.frame()[..3], [1, 1, 0]);
        let mut report = vec![0; 8];
        report.extend_from_slice(b"aabbccddee10");
        client.send(585, &report);
        let mut mid = 11u32.to_le_bytes().to_vec();
        mid.extend_from_slice(b"tcp_account");
        mid.push(0);
        mid.extend_from_slice(&0u32.to_le_bytes());
        mid.push(0);
        mid.extend_from_slice(&0u32.to_le_bytes());
        mid.extend_from_slice(&512u32.to_le_bytes());
        mid.extend_from_slice(&[0; 512 + 12 + 2]);
        let login = client.exchange(1, &mid);
        assert_eq!(login[0][..3], [1, 1, 0]);
        assert_eq!(login[0][16], 1);
        let roster = client.exchange(8, &[]);
        assert!(
            roster
                .iter()
                .any(|f| f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 2)
        );
        client
    }
    fn compare_scene(frames: Vec<Vec<u8>>, source: &Value) {
        let actual: Vec<_> = frames
            .into_iter()
            .filter(|f| {
                f[0] == 0 && matches!(u16::from_le_bytes(f[1..3].try_into().unwrap()), 23 | 24)
            })
            .collect();
        let expected = source["Frames"].as_array().unwrap();
        assert_eq!(expected.len(), 2);
        assert_eq!(actual.len(), 2, "exactly two scene publications");
        for (actual, expected) in actual.iter().zip(expected) {
            let mut original = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            // Compare all bytes after substituting only the connection-local
            // sequence/checksum; the actual TCP stream validated both above.
            original[11..13].copy_from_slice(&actual[11..13]);
            let checksum = dof100_wire::checksum(&original[11..]);
            original[7..11].copy_from_slice(&checksum.to_le_bytes());
            assert_eq!(*actual, original, "actual town resume scene frame");
        }
    }
    fn move_to(position: resume::Position) -> Vec<u8> {
        let mut body = vec![0; 7];
        body[..2].copy_from_slice(&(position.x as u16).to_le_bytes());
        body[2..4].copy_from_slice(&(position.y as u16).to_le_bytes());
        body[4] = position.dir;
        body
    }

    let source = source();
    let cases = source["Cases"].as_array().unwrap();
    let direct = &cases[0];
    let c36 = &cases[1];
    let fallback = &cases[5];
    let held = &cases[6];
    assert_eq!(held["Held"], true);
    let public_source = town_resume_source::component("TownResume");
    let c7 = &public_source["PublicCases"][0];
    let close = &public_source["PublicCases"][1];
    assert_eq!(c7["C7"], true);
    assert_eq!(close["C7"], false);
    let direct_saved = resume::read(&row(&direct["PhysicalAfterRow"])).unwrap();
    let c7_saved = resume::read(&row(&c7["PhysicalAfterRow"])).unwrap();
    let close_saved = resume::read(&row(&close["PhysicalAfterRow"])).unwrap();
    assert_ne!(direct_saved, c7_saved);
    assert_eq!(c7_saved, close_saved);

    let store = Arc::new(NativeMysqlStore::open(config()).unwrap());
    let mut db = sql();
    seed(&mut db, direct);
    let id = row(&direct["PhysicalBeforeRow"]).id;
    let pending = Arc::new(PendingLogins::default());
    let clock = Arc::new(Clock {
        unix: direct["Now"].as_u64().unwrap() * 1000,
        tick: AtomicI64::new(1_000),
        wall_reads: AtomicU64::new(0),
    });
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let start_game = || {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        (address, server)
    };
    let (address, game) = start_game();
    let mut client = connect(auth_address, address);
    client.select();
    compare_scene(
        client.exchange(
            35,
            &STANDARD.decode(direct["Body"].as_str().unwrap()).unwrap(),
        ),
        direct,
    );
    assert_eq!(resume::read(&physical(&mut db, id)), Some(direct_saved));

    // Ordinary movement is volatile until roster return. C7 must remember
    // the departing selected role before unregistering it.
    assert!(
        client
            .exchange(35, &move_to(c7_saved))
            .iter()
            .all(|f| f[0] != 0
                || !matches!(u16::from_le_bytes(f[1..3].try_into().unwrap()), 23 | 24))
    );
    assert_eq!(resume::read(&physical(&mut db, id)), Some(direct_saved));
    let frames = client.exchange(7, &[]);
    assert!(
        frames.iter().any(|f| f[0] == 1
            && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 7
            && f[16] == 1)
    );
    assert_eq!(resume::read(&physical(&mut db, id)), Some(c7_saved));

    client.select();
    compare_scene(
        client.exchange(36, &STANDARD.decode(c36["Body"].as_str().unwrap()).unwrap()),
        c36,
    );
    assert_eq!(resume::read(&physical(&mut db, id)), Some(direct_saved));

    // Close a live socket without C7. A fresh production host instance then
    // reads the durable SQL position instead of inferring it from the old session.
    client.exchange(35, &move_to(close_saved));
    assert_eq!(resume::read(&physical(&mut db, id)), Some(direct_saved));
    drop(client);
    game.stop();
    assert_eq!(resume::read(&physical(&mut db, id)), Some(close_saved));

    let (address, game) = start_game();
    let mut client = connect(auth_address, address);
    client.select();
    // The client starts walking towards the mat and sends no final C35.
    // Reproduce the original C623 motion setup and advance the deterministic
    // tick past the Source due time; the native idle loop must publish itself.
    let motion = &held["BeforeRuntime"]["SeriaMotion"];
    let mut body = vec![0; 13];
    body[..2].copy_from_slice(&(motion["X"].as_u64().unwrap() as u16).to_le_bytes());
    body[2..4].copy_from_slice(&(motion["Y"].as_u64().unwrap() as u16).to_le_bytes());
    body[4] = 2;
    body[5..7].copy_from_slice(&(motion["Speed"].as_u64().unwrap() as u16).to_le_bytes());
    body[7] = 3;
    assert!(
        client
            .exchange(623, &body)
            .iter()
            .all(|f| f[0] != 0
                || !matches!(u16::from_le_bytes(f[1..3].try_into().unwrap()), 23 | 24))
    );
    assert_eq!(resume::read(&physical(&mut db, id)), Some(close_saved));
    clock.await_idle();
    clock.tick.store(1_600, Ordering::SeqCst);
    compare_scene(vec![client.frame(), client.frame()], held);
    // The AfterScene save can occur just after the second frame. Synchronize
    // with the common dispatcher rather than racing that actual write.
    client.send(637, &[]);
    assert_eq!(client.frame()[..3], [1, 125, 2]);
    assert_eq!(resume::read(&physical(&mut db, id)), Some(direct_saved));

    // Original C4 malformed-value admissions and read-default shapes, not
    // invented examples. Keep all unrelated physical data intact. Every case
    // must reach native C4 and then the exact Source default-door scene, with
    // the malformed/missing saved value unchanged in SQL.
    let mut shapes: Vec<Option<Value>> = source["AdmissionCases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| {
            row(&case["RowBefore"])
                .state()
                .unwrap()
                .get("last_public_town")
                .cloned()
        })
        .collect();
    for name in ["read-3", "read-8"] {
        let case = public_source["ReadCases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["Name"] == name)
            .unwrap();
        shapes.push(
            row(&case["Row"])
                .state()
                .unwrap()
                .get("last_public_town")
                .cloned(),
        );
    }
    assert_eq!(shapes.len(), 9);
    for shape in shapes {
        let roster_return = client.exchange(7, &[]);
        assert!(roster_return.iter().any(|f| f[0] == 1
            && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 7
            && f[16] == 1));
        let mut physical_row = physical(&mut db, id);
        let mut state = physical_row.state().unwrap();
        if let Some(value) = shape.as_ref() {
            state["last_public_town"] = value.clone();
        } else {
            state.as_object_mut().unwrap().remove("last_public_town");
        }
        physical_row.state_json = state.to_string();
        db.exec_drop(
            "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
            params! {"row"=>serde_json::to_string(&physical_row).unwrap(),"id"=>id},
        )
        .unwrap();
        assert_eq!(db.affected_rows(), 1);
        client.exchange(8, &[]);
        client.select();
        compare_scene(
            client.exchange(
                35,
                &STANDARD.decode(fallback["Body"].as_str().unwrap()).unwrap(),
            ),
            fallback,
        );
        assert_eq!(
            physical(&mut db, id)
                .state()
                .unwrap()
                .get("last_public_town"),
            shape.as_ref()
        );
    }
    drop(client);
    game.stop();
    auth.stop();
    println!(
        "RUST_TOWN_RESUME_NATIVE_TCP_PASS http=2 select=12 scene-frames=24 held=actual-idle malformed=9 roster-save=1 disconnect-save=1"
    );
}
