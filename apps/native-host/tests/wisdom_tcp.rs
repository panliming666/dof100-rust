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
fn held(row: &CharacterRecord, item: i64) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1].as_i64() == Some(item))
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn check_ground(row: &[u8], difficulty: u8) -> (u32, i64, i64) {
    assert_eq!(row.len(), 161);
    let key = u32::from_le_bytes(row[..4].try_into().unwrap());
    let scene = u16::from_le_bytes(row[4..6].try_into().unwrap());
    assert_eq!(key, 10000 + u32::from(scene));
    let item = i64::from(u32::from_le_bytes(row[6..10].try_into().unwrap()));
    let count = i64::from(u32::from_le_bytes(row[10..14].try_into().unwrap()));
    let rule = wisdom_pillar::pickup::metadata().unwrap()["Items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["Item"] == item)
        .expect("published item belongs to original Wisdom union");
    if rule["Equipment"] == true {
        assert_eq!(count, 1);
    } else {
        let material = wisdom_pillar::metadata().unwrap()["Rules"]["materials"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["itemId"] == item)
            .unwrap();
        let range = &material["quantities"][usize::from(difficulty != 0)];
        assert!(
            (range["minimum"].as_i64().unwrap()..=range["maximum"].as_i64().unwrap())
                .contains(&count)
        );
    }
    (key, item, count)
}
#[test]
#[ignore = "real fd72 Wisdom admission/loading/pillar/explicit settlement and direct return; independent trusted RNG"]
fn actual_fd72_wisdom_paid_host_tcp() {
    wisdom_paid_host_tcp(false, false);
}

#[test]
#[ignore = "actual fd72 same-owner first guild clear and isolated direct next-week claim, no live claim or shop"]
fn actual_fd72_first_guild_week_claim_service() {
    wisdom_paid_host_tcp(true, false);
}

#[test]
#[ignore = "actual fd72 genuine first guild contribution, direct weekly claim, five paid store-only exchanges"]
fn actual_fd72_first_guild_week_paid_service() {
    wisdom_paid_host_tcp(true, true);
}

fn wisdom_paid_host_tcp(first_claim: bool, paid: bool) {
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
    let guild_flow = first_claim || source["GuildFlow"] == true;
    let families: Vec<&Value> = if first_claim {
        assert_eq!(
            source["Scope"],
            if paid {
                "source-store-explicit-calendar-paid-only"
            } else {
                "source-store-explicit-calendar-only"
            }
        );
        assert_eq!(source["WeekShop"]["StoreOnly"], true);
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        vec![&source["ContributionFlow"]]
    } else {
        source["WisdomFlow"]["Families"]
            .as_array()
            .unwrap()
            .iter()
            .collect()
    };
    let family_count = if first_claim {
        1
    } else if guild_flow {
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
        let fixture_password = if first_claim {
            std::env::var("F082_FIXTURE_PASSWORD").unwrap()
        } else {
            "wisdom-fixture-only".into()
        };
        let fixture_mac = if first_claim {
            std::env::var("F082_FIXTURE_MAC").unwrap()
        } else {
            "aabbccddee76".into()
        };
        let mac = fixture_mac.as_str();
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":fixture_password,"mac":mac})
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
        let difficulty = if first_claim {
            let original = family["Commands"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Name"] == "entry")
                .unwrap();
            let body = decode(&original["Body"]);
            assert_eq!(body.len(), 5);
            assert_eq!(body[4], 0);
            0
        } else {
            family["Difficulty"].as_u64().unwrap() as u8
        };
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
        let mut old_pickup_key = None;
        if source["InventoryBoundary"] == true {
            let carried = granted.iter().find(|p| opcode(p) == 38).unwrap();
            let rows = u16::from_le_bytes(carried[18..20].try_into().unwrap()) as usize;
            let (key, item, count) = carried[20..20 + 161 * rows]
                .chunks_exact(161)
                .map(|r| check_ground(r, difficulty))
                .find(|(_, item, _)| *item == 10313459)
                .expect("original always-material published by native paid run");
            let before = store.account_snapshot(owner).unwrap();
            assert_eq!(
                before.globals["AccountFixedMaterials"][owner]["Counts"][0],
                23
            );
            let previous = before.characters.iter().find(|r| r.id == id).unwrap();
            assert!(
                !previous.state().unwrap()["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|r| r[1] == 3033)
            );
            let full = family["InventoryFull"].as_bool().unwrap();
            if full {
                assert_eq!(
                    previous.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|r| r[0].as_i64().is_some_and(|n| (121..=152).contains(&n)))
                        .count(),
                    32
                );
            }
            let picked = command(&mut socket, &mut sequence, 43, &key.to_le_bytes());
            let after = store.account_snapshot(owner).unwrap();
            let current = after.characters.iter().find(|r| r.id == id).unwrap();
            assert_eq!(
                after.globals["AccountFixedMaterials"][owner],
                before.globals["AccountFixedMaterials"][owner],
                "pickup never changes the shared pool"
            );
            if full {
                assert_eq!(picked.len(), 1);
                assert_eq!(&picked[0][16..], &[0, 22, 0]);
                assert_eq!(current, previous);
                assert_eq!(after.revision, before.revision);
            } else {
                assert_eq!(
                    picked.iter().map(|p| (p[0], opcode(p))).collect::<Vec<_>>(),
                    vec![(1, 43), (0, 39), (0, 14), (0, 53)]
                );
                assert_eq!(&picked[0][16..], &[1]);
                assert_eq!(after.revision, before.revision + 1);
                assert_eq!(held(current, item) - held(previous, item), count);
            }
            let repeated = command(&mut socket, &mut sequence, 43, &key.to_le_bytes());
            if full {
                assert_eq!(repeated.len(), 1);
                assert_eq!(&repeated[0][16..], &[0, 22, 0]);
            } else {
                assert_eq!(
                    repeated
                        .iter()
                        .map(|p| (p[0], opcode(p)))
                        .collect::<Vec<_>>(),
                    vec![(1, 43), (0, 39), (0, 53)]
                );
            }
            assert_eq!(
                store.account_snapshot(owner).unwrap().revision,
                after.revision
            );
            assert_eq!(self::current(&store, owner, id), *current);
            let clear = command(&mut socket, &mut sequence, 46, &[]);
            assert_eq!(clear.iter().filter(|p| opcode(p) == 1140).count(), 1);
            for op in [34, 37, 35, 561, 36] {
                assert!(clear.iter().any(|p| opcode(p) == op));
            }
            let cleared = store.account_snapshot(owner).unwrap();
            assert_eq!(
                cleared.globals["AccountFixedMaterials"][owner],
                after.globals["AccountFixedMaterials"][owner]
            );
            let repeat_clear = command(&mut socket, &mut sequence, 46, &[]);
            assert!(
                !repeat_clear
                    .iter()
                    .any(|p| matches!(opcode(p), 1140 | 34 | 35))
            );
            assert_eq!(
                store.account_snapshot(owner).unwrap().revision,
                cleared.revision
            );
            let exit = command(&mut socket, &mut sequence, 42, &[]);
            assert!(!exit.iter().any(|p| opcode(p) == 1140));
            assert!(
                exit.iter()
                    .any(|p| p[0] == 1 && opcode(p) == 42 && p[16] == 1)
            );
            assert_eq!(
                store.account_snapshot(owner).unwrap().revision,
                cleared.revision
            );
            drop(socket);
            server.stop();
            continue;
        } else if source["PickupFlow"] == true {
            for body in [vec![0], u32::MAX.to_le_bytes().to_vec()] {
                let before = store.account_snapshot(owner).unwrap().revision;
                let rejected = command(&mut socket, &mut sequence, 43, &body);
                assert_eq!(rejected.len(), 1);
                assert_eq!(
                    (rejected[0][0], opcode(&rejected[0]), &rejected[0][16..]),
                    (1, 43, &[0, 22, 0][..])
                );
                assert_eq!(store.account_snapshot(owner).unwrap().revision, before);
            }
            let carried = granted.iter().find(|p| opcode(p) == 38).unwrap();
            let body = &carried[16..];
            let count = u16::from_le_bytes(body[2..4].try_into().unwrap()) as usize;
            assert!(count > 0);
            assert_eq!(body.len(), 4 + count * 161 + 5);
            for ground in body[4..4 + count * 161].chunks_exact(161) {
                let (key, item, count) = check_ground(ground, difficulty);
                old_pickup_key.get_or_insert(key);
                let before = store.account_snapshot(owner).unwrap();
                let previous = before.characters.iter().find(|r| r.id == id).unwrap();
                let picked = command(&mut socket, &mut sequence, 43, &key.to_le_bytes());
                assert_eq!(
                    picked.iter().map(|p| (p[0], opcode(p))).collect::<Vec<_>>(),
                    vec![(1, 43), (0, 39), (0, 14), (0, 53)],
                    "complete factory pickup and common suffix"
                );
                assert_eq!(&picked[0][16..], &[1]);
                let after = store.account_snapshot(owner).unwrap();
                assert_eq!(after.revision, before.revision + 1);
                let current = after.characters.iter().find(|r| r.id == id).unwrap();
                assert_eq!(
                    held(current, item) - held(previous, item),
                    count,
                    "exact actual published asset delta"
                );
                let value = current.state().unwrap();
                let receipt = format!(
                    "pickup:{}:{key}",
                    621_355_968_000_000_000i64 + now as i64 * 10_000
                );
                assert_eq!(value["dungeon_reward_receipts"][receipt], true);
                let update = &picked[2][16..];
                assert_eq!(update.len(), 156);
                assert_eq!(&update[..3], &[0, 1, 0]);
                let slot = u16::from_le_bytes(update[3..5].try_into().unwrap());
                assert_eq!(
                    u32::from_le_bytes(update[5..9].try_into().unwrap()),
                    item as u32
                );
                let saved = value["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r[0] == slot && r[1] == item)
                    .unwrap();
                assert_eq!(
                    u32::from_le_bytes(update[9..13].try_into().unwrap()) as i64,
                    saved[2].as_i64().unwrap()
                );
                let rule = wisdom_pillar::pickup::metadata().unwrap()["Items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["Item"] == item)
                    .unwrap();
                if rule["Rarity"] == 7 {
                    let myth = value["equipment_craft"][slot.to_string()]["Myth"]
                        .as_str()
                        .unwrap();
                    assert!(wisdom_pillar::pickup::valid_options(item, myth).unwrap());
                }
                let mut attributes = [0; 143];
                attributes[1..3]
                    .copy_from_slice(&(rule["Durability"].as_u64().unwrap() as u16).to_le_bytes());
                let mut persisted_update = vec![0, 1, 0];
                persisted_update.extend(
                    dof100_wire::InventoryRow153 {
                        slot,
                        template: item as u32,
                        quantity: saved[2].as_u64().unwrap() as u32,
                        attributes,
                    }
                    .encode(),
                );
                dof100_native_host::craft::NativeCraftView::read(&value)
                    .unwrap()
                    .project_packet(0, 14, &mut persisted_update)
                    .unwrap();
                assert_eq!(
                    update, persisted_update,
                    "wire attributes match the actual stored one-copy craft"
                );
                let mut removed = key.to_le_bytes().to_vec();
                removed.extend(id.to_le_bytes());
                removed.extend([0; 8]);
                removed.extend(id.to_le_bytes());
                removed.extend(slot.to_le_bytes());
                removed.push(0);
                assert_eq!(&picked[1][16..], removed);
                let repeated = command(&mut socket, &mut sequence, 43, &key.to_le_bytes());
                assert_eq!(
                    repeated
                        .iter()
                        .map(|p| (p[0], opcode(p)))
                        .collect::<Vec<_>>(),
                    vec![(1, 43), (0, 39), (0, 53)]
                );
                assert_eq!(&repeated[0][16..], &[1]);
                assert_eq!(&repeated[1][16..], removed);
                assert_eq!(
                    self::current(&store, owner, id),
                    *current,
                    "repeated pickup cannot change the stored role"
                );
                assert_eq!(
                    store.account_snapshot(owner).unwrap().revision,
                    after.revision
                );
            }
            let denied = command(&mut socket, &mut sequence, 45, &[0, 0]);
            assert!(!denied.iter().any(|p| opcode(p) == 29));
        }
        let before_settle = store.account_snapshot(owner).unwrap();
        if difficulty == 0 {
            let settled = command(&mut socket, &mut sequence, 46, &[]);
            assert_eq!(settled.iter().filter(|p| opcode(p) == 1140).count(), 1);
            for op in [34, 37, 35, 561, 36] {
                assert!(settled.iter().any(|p| opcode(p) == op));
            }
            let after = store.account_snapshot(owner).unwrap();
            if source["PetFlow"] == true || guild_flow {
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
            if guild_flow {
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
        if let Some(key) = old_pickup_key {
            let rejected = command(&mut socket, &mut sequence, 43, &key.to_le_bytes());
            assert_eq!(rejected.len(), 1);
            assert_eq!(
                (rejected[0][0], opcode(&rejected[0]), &rejected[0][16..]),
                (1, 43, &[0, 22, 0][..])
            );
            assert_eq!(
                store.account_snapshot(owner).unwrap().revision,
                before_exit.revision
            );
        }
        if difficulty == 1 {
            assert_eq!(
                store.account_snapshot(owner).unwrap().globals["AdventureAccounts"][owner]["EpicPieces"],
                before_settle.globals["AdventureAccounts"][owner]["EpicPieces"]
            );
        }
        drop(socket);
        server.stop();
        if first_claim {
            first_guild_week_claim(&store, &mut sql, owner, id, now, &source["WeekShop"], paid);
        }
    }
    if first_claim {
        assert!(total_kills > 0);
        if paid {
            println!(
                "NATIVE_F082_FIRST_WEEK_PAID_PASS actual-clear=1 claim=1 purchase=5 cost=60 depleted=1 rollback=2 live-claim=false live-shop=false"
            );
            return;
        }
        println!(
            "NATIVE_F082_FIRST_WEEK_CLAIM_PASS actual-clear=1 explicit-store-week=1 coins=300 rollback=1 repeated-zero=1 live-claim=false shop=false"
        );
        return;
    }
    assert!(total_kills >= 40);
    if source["InventoryBoundary"] == true {
        println!(
            "NATIVE_FD72_WISDOM_INVENTORY_TCP_PASS families=2 positive-pool=true full-materials=true actual-c4-entry=true duplicate-zero-write=true"
        );
        return;
    }
    if source["PickupFlow"] == true {
        println!(
            "NATIVE_FD72_WISDOM_PICKUP_TCP_PASS families=2 source-pool=true exact-delta=true duplicate-zero-write=true old-instance-rejected=true"
        );
    }
    println!(
        "NATIVE_FD72_WISDOM_TCP_PASS families={family_count} actual-c4-entry=true original-room-bodies=true one-pillar=true explicit46=true direct42-no-fragments=true rng-independent=true"
    );
}

fn first_guild_week_claim(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    owner: &str,
    id: u16,
    actual_now: u64,
    evidence: &Value,
    paid: bool,
) {
    use dof100_native_host::guild::week_claim::{
        Purchase, buy_first_week_product, claim_first_week,
    };
    fn capture(sql: &mut Conn) -> Value {
        let (revision, globals): (i64, String) = sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        let accounts: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
            .unwrap();
        let characters: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
            .unwrap();
        let documents: Vec<(String, i64, String)> = sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap();
        json!({"Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,"Documents":documents})
    }
    let expected_source = evidence["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == "claim")
        .unwrap();
    assert_eq!(evidence["AccruedDue"], 300);
    assert_eq!(expected_source["Coins"], 300);
    let at = evidence["NextWeek"].as_i64().unwrap();
    assert_eq!(expected_source["Now"], at);
    assert_eq!(
        evidence["NewWeek"].as_i64().unwrap(),
        evidence["OldWeek"].as_i64().unwrap() + 1
    );
    let snap = store.account_snapshot(owner).unwrap();
    let selected = snap
        .characters
        .iter()
        .find(|r| r.id == id && r.account_id == owner)
        .unwrap();
    let member_key = id.to_string();
    let native_ticks = 621_355_968_000_000_000i64 + actual_now as i64 * 10_000;
    assert_eq!(
        snap.globals["Guilds"]["People"][&member_key]["LastClear"],
        native_ticks
    );
    let mut source_before = expected_source["Before"]["Globals"]["Guilds"].clone();
    source_before["People"][&member_key]["LastClear"] = json!(native_ticks);
    assert_eq!(snap.globals["Guilds"], source_before);
    assert_eq!(held(selected, 490011648), 0);
    let old = capture(sql);
    let assert_no_write = |sql: &mut Conn, old: &Value| assert_eq!(capture(sql), *old);
    assert!(
        claim_first_week(store, &snap, selected, (actual_now / 1000) as i64)
            .unwrap()
            .is_err()
    );
    assert_no_write(sql, &old);
    let mut wrong = selected.clone();
    wrong.account_id.push_str("_different");
    assert!(claim_first_week(store, &snap, &wrong, at).unwrap().is_err());
    assert_no_write(sql, &old);
    let mut stale = snap.clone();
    stale.revision -= 1;
    assert!(
        claim_first_week(store, &stale, selected, at)
            .unwrap()
            .is_err()
    );
    assert_no_write(sql, &old);
    sql.query_drop("CREATE TRIGGER f082_guild_claim_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated native guild week claim'").unwrap();
    let fault = claim_first_week(store, &snap, selected, at);
    sql.query_drop("DROP TRIGGER f082_guild_claim_fault")
        .unwrap();
    assert_eq!(
        fault.unwrap().err(),
        Some("存档写入失败，未扣费或发放奖励，请稍后重试。")
    );
    assert_no_write(sql, &old);
    let claim = claim_first_week(store, &snap, selected, at)
        .unwrap()
        .unwrap_or_else(|message| panic!("native scoped claim rejected {message}"));
    assert_eq!(claim.count, 300);
    let final_snap = store.account_snapshot(owner).unwrap();
    assert_eq!(final_snap.revision, snap.revision + 1);
    let mut expected_globals = snap.globals.clone();
    expected_globals["Guilds"] = expected_source["After"]["Globals"]["Guilds"].clone();
    expected_globals["Guilds"]["People"][&member_key]["LastClear"] = json!(native_ticks);
    assert_eq!(final_snap.globals, expected_globals);
    let actual = final_snap.characters.iter().find(|r| r.id == id).unwrap();
    assert_eq!(claim.saved.character, *actual);
    assert_eq!(held(actual, 490011648), 300);
    let source_row: CharacterRecord =
        serde_json::from_value(expected_source["After"]["Characters"][0].clone()).unwrap();
    let source_state = source_row.state().unwrap();
    let source_coin = source_state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r[1] == 490011648)
        .unwrap();
    assert_eq!(source_coin, &json!([claim.slot, 490011648, 300]));
    let mut before_state = selected.state().unwrap();
    let mut actual_state = actual.state().unwrap();
    let original_inventory = before_state
        .as_object_mut()
        .unwrap()
        .remove("inventory")
        .unwrap();
    let received_inventory = actual_state
        .as_object_mut()
        .unwrap()
        .remove("inventory")
        .unwrap();
    assert_eq!(before_state, actual_state);
    let mut expected_inventory = original_inventory.as_array().unwrap().clone();
    expected_inventory.push(source_coin.clone());
    expected_inventory.sort_by_key(|r| r[0].as_i64().unwrap());
    assert_eq!(received_inventory, json!(expected_inventory));
    let after = capture(sql);
    for field in ["Accounts", "Documents"] {
        assert_eq!(old[field], after[field]);
    }
    assert!(
        claim_first_week(store, &final_snap, actual, at)
            .unwrap()
            .is_err()
    );
    assert_no_write(sql, &after);
    assert!(
        claim_first_week(store, &snap, selected, at)
            .unwrap()
            .is_err()
    );
    assert_no_write(sql, &after);
    if !paid {
        return;
    }
    const PRODUCT: i64 = 490001533;
    let cases = evidence["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 15);
    let find = |label: &str| cases.iter().find(|c| c["Label"] == label).unwrap();
    let mut last: Option<Purchase> = None;
    let mut current = final_snap;
    let mut before = after;
    for count in 1..=5 {
        let row = current.characters.iter().find(|r| r.id == id).unwrap();
        let proof = last
            .as_ref()
            .map_or(claim.purchase_authority(), |p| p.purchase_authority());
        if count == 1 {
            for (item, quantity) in [(PRODUCT, 0), (PRODUCT, 6), (490001534, 1)] {
                assert!(
                    buy_first_week_product(store, &current, row, proof, at, item, quantity)
                        .unwrap()
                        .is_err()
                );
                assert_no_write(sql, &before);
            }
            let mut wrong = row.clone();
            wrong.account_id.push_str("_different");
            assert!(
                buy_first_week_product(store, &current, &wrong, proof, at, PRODUCT, 1)
                    .unwrap()
                    .is_err()
            );
            assert_no_write(sql, &before);
            assert!(
                buy_first_week_product(
                    store,
                    &current,
                    row,
                    proof,
                    (actual_now / 1000) as i64,
                    PRODUCT,
                    1
                )
                .unwrap()
                .is_err()
            );
            assert_no_write(sql, &before);
            sql.query_drop("CREATE TRIGGER f082_guild_buy_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated native guild paid exchange'").unwrap();
            let fault = buy_first_week_product(store, &current, row, proof, at, PRODUCT, 1);
            sql.query_drop("DROP TRIGGER f082_guild_buy_fault").unwrap();
            assert_eq!(
                fault.unwrap().err(),
                Some("存档写入失败，未扣费或发放奖励，请稍后重试。")
            );
            assert_no_write(sql, &before);
        }
        let bought = buy_first_week_product(store, &current, row, proof, at, PRODUCT, 1)
            .unwrap()
            .unwrap_or_else(|m| panic!("native scoped paid exchange rejected {m}"));
        let next = store.account_snapshot(owner).unwrap();
        let after_row = next.characters.iter().find(|r| r.id == id).unwrap();
        assert_eq!(bought.saved.character, *after_row);
        assert_eq!(next.revision, current.revision + 1);
        assert_eq!(next.globals, current.globals);
        assert_eq!(held(after_row, 490011648), 300 - 60 * count);
        assert_eq!(held(after_row, PRODUCT), count);
        assert_eq!(bought.count, count);
        let label = if count == 1 {
            "buy".to_string()
        } else {
            format!("buy-{count}")
        };
        let source = find(&label);
        assert_eq!(source["Success"], true);
        assert_eq!(source["Coins"], 300 - 60 * count);
        assert_eq!(source["Product"], count);
        let sr: CharacterRecord =
            serde_json::from_value(source["After"]["Characters"][0].clone()).unwrap();
        let source_state = sr.state().unwrap();
        assert!(
            source_state["inventory"]
                .as_array()
                .unwrap()
                .contains(&json!([bought.slot, PRODUCT, count]))
        );
        let mut prior_state = row.state().unwrap();
        let mut next_state = after_row.state().unwrap();
        let prior_bag = prior_state
            .as_object_mut()
            .unwrap()
            .remove("inventory")
            .unwrap();
        let actual_bag = next_state
            .as_object_mut()
            .unwrap()
            .remove("inventory")
            .unwrap();
        assert_eq!(prior_state, next_state);
        let mut expected_bag = prior_bag
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[1] != 490011648 && r[1] != PRODUCT)
            .cloned()
            .collect::<Vec<_>>();
        if count < 5 {
            expected_bag.push(json!([claim.slot, 490011648, 300 - 60 * count]));
        }
        expected_bag.push(json!([bought.slot, PRODUCT, count]));
        expected_bag.sort_by_key(|r| r[0].as_i64().unwrap());
        assert_eq!(actual_bag, json!(expected_bag));
        let mut expected_globals = source["After"]["Globals"]["Guilds"].clone();
        expected_globals["People"][&member_key]["LastClear"] = json!(native_ticks);
        assert_eq!(next.globals["Guilds"], expected_globals);
        let physical = capture(sql);
        for field in ["Accounts", "Documents"] {
            assert_eq!(before[field], physical[field]);
        }
        assert!(
            buy_first_week_product(store, &current, row, proof, at, PRODUCT, 1)
                .unwrap()
                .is_err()
        );
        assert_no_write(sql, &physical);
        last = Some(bought);
        current = next;
        before = physical;
    }
    let row = current.characters.iter().find(|r| r.id == id).unwrap();
    let proof = last.as_ref().unwrap().purchase_authority();
    assert_eq!(find("depleted-buy")["Success"], false);
    assert!(
        buy_first_week_product(store, &current, row, proof, at, PRODUCT, 1)
            .unwrap()
            .is_err()
    );
    assert_no_write(sql, &before);
}
