include!("aurora_rules.rs");
use dof100_native_host::wisdom_pillar::{self, combat};
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn command(socket: &mut TcpStream, sequence: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    eprintln!("FIXTURE_CHECKPOINT wisdom_tcp_command index={op}");
    request(socket, sequence, op, body);
    barrier(socket, sequence)
}
fn kill(id: u32) -> Vec<u8> {
    let mut body = vec![0; 38];
    body[..4].copy_from_slice(&id.to_le_bytes());
    body
}
fn stones(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == 10312874)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn current(store: &NativeMysqlStore, owner: &str, id: u16) -> CharacterRecord {
    store
        .account_snapshot(owner)
        .unwrap()
        .characters
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
}
#[test]
#[ignore = "real fd72 Wisdom admission/loading/pillar/explicit settlement and direct return; independent trusted RNG"]
fn actual_fd72_wisdom_paid_host_tcp() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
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
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    let family_count = if source["GuildFlow"] == true {
        3
    } else if source["PetFlow"] == true {
        4
    } else {
        2
    };
    assert_eq!(families.len(), family_count);
    let mut total_kills = 0;
    for family in families {
        let select = family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["Name"] == "select")
            .unwrap();
        seed(&mut sql, &select["Before"]);
        let owner = family["Owner"].as_str().unwrap();
        let id = family["Created"]["Id"].as_u64().unwrap() as u16;
        let now = select["Now"].as_u64().unwrap() * 1000;
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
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
            Arc::new(Clock(now)),
        )
        .unwrap();
        let auth = AuthService::new(store.clone(), pending);
        let mac = "aabbccddee76";
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":"wisdom-fixture-only","mac":mac})
                )
                .unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        let mut socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        frame(&mut socket);
        let mut sequence = 0;
        command(
            &mut socket,
            &mut sequence,
            585,
            &[&[0u8; 8][..], mac.as_bytes()].concat(),
        );
        command(&mut socket, &mut sequence, 8, &[]);
        let selected = command(&mut socket, &mut sequence, 4, &[0, 0]);
        assert!(
            selected
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 4 && p[16] == 1),
            "actual C4 ACK"
        );
        command(&mut socket, &mut sequence, 1715, &[]);
        command(&mut socket, &mut sequence, 35, &[44, 1, 250, 0, 5, 0, 0]);
        let mut area = 78u32.to_le_bytes().to_vec();
        area.push(0);
        area.extend(300u16.to_le_bytes());
        area.extend(250u16.to_le_bytes());
        area.push(5);
        let gate = command(&mut socket, &mut sequence, 36, &area);
        assert!(
            gate.iter()
                .any(|p| opcode(p) == 23 && p[18..22] == 78u32.to_le_bytes())
        );
        let before = current(&store, owner, id);
        let difficulty = family["Difficulty"].as_u64().unwrap() as u8;
        let mut body = wisdom_pillar::DUNGEON.to_le_bytes().to_vec();
        body.push(difficulty);
        eprintln!("FIXTURE_CHECKPOINT wisdom_tcp_entry index={difficulty}");
        let entered = command(&mut socket, &mut sequence, 16, &body);
        assert!(
            entered
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 16 && p[16] == 1),
            "actual paid Wisdom C16"
        );
        let after = current(&store, owner, id);
        assert_eq!(stones(&before) - stones(&after), 18);
        assert_eq!(
            before.state().unwrap()["fatigue"].as_i64().unwrap()
                - after.state().unwrap()["fatigue"].as_i64().unwrap(),
            8
        );
        let maps = wisdom_pillar::entry::metadata().unwrap()["Maps"]
            .as_array()
            .unwrap();
        let first = maps.iter().find(|m| m["Map"] == 100000221).unwrap();
        let original_first = decode(&first["Bodies"][0]["Body"]);
        assert!(
            entered
                .iter()
                .any(|p| opcode(p) == 29 && p[16..] == original_first)
        );
        let ready = command(&mut socket, &mut sequence, 37, &[]);
        assert!(ready.iter().any(|p| p[0] == 1 && opcode(p) == 37));
        let moved = command(&mut socket, &mut sequence, 45, &[1, 0]);
        let map_packet = moved
            .iter()
            .find(|p| opcode(p) == 29)
            .expect("actual selected boss room N29");
        let map = maps
            .iter()
            .filter(|m| m["Map"] != 100000221)
            .find(|m| {
                m["Bodies"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|b| decode(&b["Body"]) == map_packet[16..])
            })
            .expect("entire boss room body is an original raw template");
        let map = map["Map"].as_u64().unwrap() as u32;
        assert!(moved.iter().any(|p| opcode(p) == 1774));
        command(&mut socket, &mut sequence, 37, &[]);
        let pillar = wisdom_pillar::reward_actor(map).unwrap();
        let early = command(&mut socket, &mut sequence, 39, &kill(pillar));
        assert!(!early.iter().any(|p| opcode(p) == 38));
        for monster in combat::metadata().unwrap()["Actors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["Map"].as_u64() == Some(u64::from(map)))
        {
            let actor = monster["Actor"].as_u64().unwrap() as u32;
            let result = command(&mut socket, &mut sequence, 39, &kill(actor));
            assert!(
                result
                    .iter()
                    .any(|p| opcode(p) == 38 && p[16..18] == (actor as u16).to_le_bytes())
            );
            assert!(!result.iter().any(|p| opcode(p) == 31));
            total_kills += 1;
        }
        let granted = command(&mut socket, &mut sequence, 39, &kill(pillar));
        assert_eq!(granted.iter().filter(|p| opcode(p) == 38).count(), 1);
        assert_eq!(granted.iter().filter(|p| opcode(p) == 31).count(), 1);
        let repeat = command(&mut socket, &mut sequence, 39, &kill(pillar));
        assert!(!repeat.iter().any(|p| opcode(p) == 38 || opcode(p) == 31));
        let before_settle = store.account_snapshot(owner).unwrap();
        if difficulty == 0 {
            let settled = command(&mut socket, &mut sequence, 46, &[]);
            assert_eq!(settled.iter().filter(|p| opcode(p) == 1140).count(), 1);
            for op in [34, 37, 35, 561, 36] {
                assert!(settled.iter().any(|p| opcode(p) == op));
            }
            let after = store.account_snapshot(owner).unwrap();
            if source["PetFlow"] == true || source["GuildFlow"] == true {
                let original = family["Commands"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["Name"] == "settle-pieces")
                    .unwrap();
                let source_pet =
                    row(&original["SelectedAfter"]).state().unwrap()["pet_inventory"].clone();
                assert_eq!(
                    after
                        .characters
                        .iter()
                        .find(|r| r.id == id)
                        .unwrap()
                        .state()
                        .unwrap()["pet_inventory"],
                    source_pet,
                    "actual host persisted the original pet result"
                );
                for opcode in [102, 105] {
                    let got = settled
                        .iter()
                        .filter(|p| self::opcode(p) == opcode)
                        .map(|p| p[16..].to_vec())
                        .collect::<Vec<_>>();
                    let expected = original["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode)
                        .filter(|p| self::opcode(p) == opcode)
                        .map(|p| p[16..].to_vec())
                        .collect::<Vec<_>>();
                    assert_eq!(
                        got, expected,
                        "actual host complete pet notification {opcode}"
                    );
                }
            }
            if source["GuildFlow"] == true {
                let original = family["Commands"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["Name"] == "settle-pieces")
                    .unwrap();
                let mut expected_guilds = original["After"]["Globals"]["Guilds"].clone();
                assert_eq!(
                    expected_guilds["People"][id.to_string()]["LastClear"],
                    original["RuntimeBefore"]["DungeonEnteredAtTicks"],
                    "Source stores its actual entry clock, not clear wall time"
                );
                // The actual TCP host uses this independently supplied fixed
                // clock. Source has its original unmodified wall clock. Only
                // this input timestamp differs; all ledger fields stay exact.
                let entered_ticks = 621_355_968_000_000_000i64 + now as i64 * 10_000;
                expected_guilds["People"][id.to_string()]["LastClear"] = json!(entered_ticks);
                assert_eq!(
                    after.globals["Guilds"], expected_guilds,
                    "real host guild clear ledger"
                );
                let original_feedback = original["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .filter(|p| opcode(p) == 488)
                    .map(|p| p[16..].to_vec())
                    .collect::<Vec<_>>();
                let actual_feedback = settled
                    .iter()
                    .filter(|p| opcode(p) == 488)
                    .map(|p| p[16..].to_vec())
                    .collect::<Vec<_>>();
                assert_eq!(
                    actual_feedback, original_feedback,
                    "complete original guild feedback"
                );
            }
            let count = |world: &Value| {
                world["AdventureAccounts"][owner]["EpicPieces"]
                    .as_object()
                    .map_or(0, |p| p.values().map(|c| c.as_i64().unwrap()).sum::<i64>())
            };
            assert_eq!(count(&after.globals) - count(&before_settle.globals), 1);
            let repeated = command(&mut socket, &mut sequence, 46, &[]);
            assert!(!repeated.iter().any(|p| matches!(opcode(p), 1140 | 34 | 35)));
            assert_eq!(
                store.account_snapshot(owner).unwrap().revision,
                after.revision
            );
        }
        let before_exit = store.account_snapshot(owner).unwrap();
        let exited = command(&mut socket, &mut sequence, 42, &[]);
        assert!(!exited.iter().any(|p| opcode(p) == 1140));
        assert!(
            exited
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 42 && p[16] == 1)
        );
        assert_eq!(
            store.account_snapshot(owner).unwrap().revision,
            before_exit.revision
        );
        if difficulty == 1 {
            assert_eq!(
                store.account_snapshot(owner).unwrap().globals["AdventureAccounts"][owner]["EpicPieces"],
                before_settle.globals["AdventureAccounts"][owner]["EpicPieces"]
            );
        }
        drop(socket);
        server.stop();
    }
    assert!(total_kills >= 40);
    println!(
        "NATIVE_FD72_WISDOM_TCP_PASS families={family_count} actual-c4-entry=true original-room-bodies=true one-pillar=true explicit46=true direct42-no-fragments=true rng-independent=true"
    );
}
