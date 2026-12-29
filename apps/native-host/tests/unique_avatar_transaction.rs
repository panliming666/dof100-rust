// Preserve the existing isolated Source SQL/TCP helpers and all their old
// assertions. Only this new exact uses the unique-avatar database namespace.
include!("aurora_rules.rs");

#[test]
#[ignore = "actual fd72 UpgradeAvatar evidence and isolated unique MySQL"]
fn actual_fd72_unique_avatar_atomic_store_and_publication() {
    use dof100_native_host::{
        ordinary3_combat::{DrawKind, LootRandom},
        store::StoreError,
        unique_avatar::{Catalog, Context, Mode, execute_with_random, publish},
    };
    use std::collections::VecDeque;
    struct Random(VecDeque<(i64, i64)>);
    impl LootRandom for Random {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let (bound, value) = self.0.pop_front().expect("unexpected random draw");
            assert_eq!(bound, max);
            Ok(value)
        }
    }
    let path = std::env::var("CSHARP_UNIQUE_AVATAR_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_UNIQUE_AVATAR_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_unique_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_UNIQUE_AVATAR_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_unique_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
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
    let cases = source["Store"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 121);
    let catalog = Catalog::pinned().unwrap();
    let mut commits = 0;
    let mut publication_faults = 0;
    for case in cases {
        seed(&mut sql, &case["DatabaseBefore"]);
        let selected = row(&case["Row"]);
        let body = decode(&case["Body"]);
        let mode = case["Mode"].as_i64().unwrap();
        let mut draws = VecDeque::from([(10000, case["Roll"].as_i64().unwrap())]);
        if case["Result"]["Upgraded"] == false {
            let outcome = (
                case["Result"]["Product"].as_u64().unwrap() as u32,
                case["Result"]["Value"].as_i64().unwrap(),
            );
            let mode = if mode == 0 {
                Mode::Crystal
            } else {
                Mode::AdvancedAvatars
            };
            let mut found = None;
            'outer: for roll in 0..10000 {
                for index in 0..if mode == Mode::Crystal { 1 } else { 40 } {
                    if catalog.failure_reward(mode, roll, index) == Some(outcome) {
                        found = Some((roll, index));
                        break 'outer;
                    }
                }
            }
            let (roll, index) = found.unwrap();
            draws.push_back((10000, i64::from(roll)));
            if mode == Mode::AdvancedAvatars {
                draws.push_back((40, index as i64));
            }
        }
        if case["Name"] == "emblem-capacity" {
            draws.extend([(10000, 0), (40, 0)]);
        }
        let context = Context {
            current_owner: true,
            phase: "Town",
            special_run_kind: 0,
            special_run_party: 0,
            raid_channel: false,
            now: case["Now"].as_i64().unwrap(),
            fixed_revision: None,
        };
        let fault = case["SqlFault"] == true;
        if fault {
            sql.query_drop("CREATE TRIGGER unique_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated unique failure'").unwrap();
        }
        let mut random = Random(draws);
        let outcome =
            execute_with_random(&store, Some(&selected), &body, &context, &mut random).unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER unique_fault").unwrap();
        }
        assert!(random.0.is_empty());
        let saved = case["Saved"].as_bool().unwrap();
        assert_eq!(outcome.prepared.is_some(), saved, "{}", case["Name"]);
        compare(
            &mut sql,
            &case["DatabaseAfter"],
            case["Name"].as_str().unwrap(),
        );
        let mut packets = Vec::new();
        publish(outcome, context.now, |packet| {
            packets.push(packet);
            Ok::<_, StoreError>(())
        })
        .unwrap();
        if saved {
            commits += 1;
            assert_eq!(
                packets
                    .iter()
                    .map(|p| (p.class, p.opcode))
                    .collect::<Vec<_>>(),
                [(1, 1787), (0, 1929), (0, 13), (0, 13), (0, 488)]
            );
            assert_eq!(packets[0].body.len(), 10);
            assert_eq!(
                packets[1].body,
                case["Result"]["Gauge"].as_i64().unwrap().to_le_bytes()[..4]
            );
            assert_eq!(packets[2].body[0], 0);
            assert_eq!(packets[3].body[0], 1);
        } else {
            assert_eq!(packets.len(), 1);
            assert_eq!(packets[0].body, [0, 0, 0]);
        }
        // Every saved state is durable before ACK, and every later publication
        // fault retains it. Exercise all five original send boundaries using
        // independent prepared values, without repeating the asset operation.
        if saved {
            for stop in 0..5 {
                let logical = row(&case["Result"]["Row"]);
                let prepared = dof100_native_host::store::PreparedSessionCommand {
                    snapshot: store.account_snapshot(&selected.account_id).unwrap(),
                    character: store
                        .characters(&selected.account_id)
                        .unwrap()
                        .into_iter()
                        .find(|r| r.id == selected.id)
                        .unwrap(),
                    packets: Vec::new(),
                };
                let result = dof100_native_host::unique_avatar::UpgradePlan {
                    character: logical,
                    account: case["WorldAfter"]["AdventureAccounts"][&selected.account_id].clone(),
                    request: dof100_native_host::unique_avatar::Request::parse(&body).unwrap(),
                    upgraded: case["Result"]["Upgraded"].as_bool().unwrap(),
                    product: case["Result"]["Product"].as_u64().unwrap() as u32,
                    value: case["Result"]["Value"].as_i64().unwrap() as i32,
                    gauge: case["Result"]["Gauge"].as_i64().unwrap() as i32,
                };
                let mut sent = 0;
                let failed = publish(
                    dof100_native_host::unique_avatar::Outcome {
                        prepared: Some(prepared),
                        result: Some(result),
                    },
                    context.now,
                    |packet| {
                        if sent == stop {
                            return Err(StoreError::Unavailable);
                        }
                        let expected = &packets[sent];
                        assert_eq!(
                            (packet.class, packet.opcode, packet.body, packet.compressed),
                            (
                                expected.class,
                                expected.opcode,
                                expected.body.clone(),
                                expected.compressed
                            )
                        );
                        sent += 1;
                        Ok(())
                    },
                );
                assert_eq!(failed, Err(StoreError::Unavailable));
                assert_eq!(sent, stop);
                publication_faults += 1;
                compare(
                    &mut sql,
                    &case["DatabaseAfter"],
                    "publication retains committed prefix",
                );
            }
        }
    }
    assert_eq!(commits, 98);
    assert_eq!(publication_faults, 490);
    println!("\nNATIVE_FD72_UNIQUE_AVATAR_SQL_PASS cases=121 commits=98 publication-faults=490");
}
