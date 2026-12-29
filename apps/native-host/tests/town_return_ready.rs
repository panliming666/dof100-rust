use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    skill_switch_projection::{self, SwitchLoadout, SwitchPart},
    store::{CharacterRecord, StoreError},
    town_login_ready, town_return_ready,
};
use serde_json::Value;

#[test]
#[ignore = "actual c1 return-readiness with original C42 prerequisites, explicit isolated Source runner"]
fn actual_csharp_c1_return_ready_order_gauge_and_publication() {
    let path = std::env::var("CSHARP_TOWN_RETURN_READY_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 33);
    let mut return_count = 0;
    let mut initial_count = 0;
    let mut failures = 0;
    let mut gauge_count = 0;
    for (index, case) in cases.iter().enumerate() {
        assert_eq!(
            case["Before"], case["After"],
            "source physical SQL authority case={index}"
        );
        let row: Option<CharacterRecord> =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        let mut marker: Option<i64> =
            serde_json::from_value(case["BeforeRuntime"]["TownLoginReadySince"].clone()).unwrap();
        let mut pending = case["BeforeRuntime"]["TownAvatarRefreshPending"]
            .as_bool()
            .unwrap();
        let mut resend = case["BeforeRuntime"]["NeedTownAvatarResend"]
            .as_bool()
            .unwrap();
        let phase = case["BeforeRuntime"]["Phase"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let initial = town_login_ready::begin(&mut marker, row.is_some(), phase, pending, opcode);
        let returned = !initial
            && town_return_ready::begin(
                &mut marker,
                row.is_some(),
                phase,
                pending,
                resend,
                opcode,
                &body,
            );
        let mut sent = Vec::new();
        let failure = case["FailAfter"].as_i64().unwrap();
        let mut result = Ok(());
        if initial || returned {
            let row = row.as_ref().unwrap();
            let facts = &case["Actor"];
            let now = case["Now"].as_i64().unwrap();
            let context = ActorContext {
                region: facts["Region"].as_u64().unwrap() as u8,
                channel: facts["Channel"].as_u64().unwrap() as u8,
                adventure_name: facts["AdventureName"].as_str().unwrap(),
                adventure_level: facts["AdventureLevel"].as_u64().unwrap() as u8,
                has_room: facts["HasRoom"].as_bool().unwrap(),
                black_diamond: facts["BlackDiamond"].as_bool().unwrap(),
                skill_contract: facts["SkillContract"].as_bool().unwrap(),
                speech_standing: facts["SpeechStanding"].as_i64().unwrap() as i32,
                guild_id: 0,
                guild_group: 0,
            };
            let actor = |detail| {
                if detail {
                    detailed_actor(row, &context, true, now)
                } else {
                    scene_actor(row, &context, now)
                }
            };
            let active = || {
                let actual = skill_switch_projection::active_switch(
                    row,
                    now,
                    case["GrowthContract"].as_bool().unwrap(),
                )?;
                let expected = SwitchLoadout {
                    skill: case["Loadout"]["Skill"].as_u64().unwrap() as u16,
                    parts: serde_json::from_value::<Vec<SwitchPart>>(
                        case["Loadout"]["Parts"].clone(),
                    )
                    .unwrap(),
                };
                assert_eq!(actual, expected, "source ActiveSwitch case={index}");
                Ok(actual)
            };
            let mut send = |packet: dof100_native_host::town_entry::EntryPacket| {
                assert!(
                    marker.is_none(),
                    "marker consumed before first getter/send case={index}"
                );
                if sent.len() as i64 == failure {
                    return Err(StoreError::Unavailable);
                }
                if packet.opcode == 1929 {
                    assert!(returned && !initial);
                    assert_eq!(
                        packet.body,
                        case["Gauge"].as_i64().unwrap().to_le_bytes()[..4]
                    );
                    gauge_count += 1;
                }
                sent.push((packet.class, packet.opcode, packet.body));
                Ok(())
            };
            if initial {
                initial_count += 1;
                result = town_login_ready::publish(row, now, actor, active, &mut send);
            } else {
                return_count += 1;
                result = town_return_ready::publish(
                    row,
                    now,
                    actor,
                    || town_return_ready::gauge(&case["Globals"], &row.account_id),
                    active,
                    &mut send,
                );
                if result.is_ok() {
                    pending = false;
                    resend = false;
                }
            }
        }
        assert_eq!(
            result.is_err(),
            !case["Error"].is_null(),
            "exception case={index}"
        );
        failures += usize::from(result.is_err());
        assert_eq!(
            marker,
            serde_json::from_value::<Option<i64>>(
                case["AfterRuntime"]["TownLoginReadySince"].clone()
            )
            .unwrap(),
            "marker case={index}"
        );
        assert_eq!(
            pending,
            case["AfterRuntime"]["TownAvatarRefreshPending"]
                .as_bool()
                .unwrap(),
            "return pending case={index}"
        );
        assert_eq!(
            resend,
            case["AfterRuntime"]["NeedTownAvatarResend"]
                .as_bool()
                .unwrap(),
            "resend case={index}"
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            sent.len(),
            frames.len(),
            "ordered prefix count case={index}"
        );
        for ((class, opcode, body), expected) in sent.iter().zip(frames) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(
                (*class, *opcode, body.as_slice()),
                (
                    expected[0],
                    u16::from_le_bytes([expected[1], expected[2]]),
                    &expected[16..]
                ),
                "entire ordered body case={index}"
            );
        }
    }
    assert_eq!(return_count, 23);
    assert_eq!(initial_count, 3);
    assert_eq!(failures, 10);
    assert_eq!(gauge_count, 15);
    println!("\nNATIVE_C1_RETURN_READY_PASS cases=33 sends=10 initial-gauge=false");
}

mod tcp {
    // Reuse the existing strict wire/checksum/sequence and physical SQL harness.
    // Its historical first-login tests remain ignored and retain their pin.
    include!("town_login_ready.rs");

    fn source_physical(sql: &mut Conn, raw: &Value, tag: &str) {
        let expected: Value = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        for (actual, field) in
            physical(sql)
                .iter()
                .zip(["Accounts", "Characters", "World", "Documents"])
        {
            let expected: Vec<String> = serde_json::from_value(expected[field].clone()).unwrap();
            assert_eq!(
                actual.len(),
                expected.len(),
                "physical row count {field} at {tag}"
            );
            for (actual, expected) in actual.iter().zip(&expected) {
                if field == "World" {
                    let (actual_revision, actual) = actual.split_once(':').unwrap();
                    let (expected_revision, expected) = expected.split_once(':').unwrap();
                    assert_eq!(
                        actual_revision, expected_revision,
                        "world revision at {tag}"
                    );
                    assert_eq!(
                        serde_json::from_str::<Value>(actual).unwrap(),
                        serde_json::from_str::<Value>(expected).unwrap(),
                        "all globals at {tag}"
                    );
                } else if field == "Documents" {
                    let a = actual.splitn(3, ':').collect::<Vec<_>>();
                    let b = expected.splitn(3, ':').collect::<Vec<_>>();
                    assert_eq!(&a[..2], &b[..2], "document key/revision at {tag}");
                    assert_eq!(
                        serde_json::from_str::<Value>(a[2]).unwrap(),
                        serde_json::from_str::<Value>(b[2]).unwrap(),
                        "entire document payload at {tag}"
                    );
                } else {
                    // Only the outer snapshot JSON encoding differs between
                    // System.Text.Json and serde (e.g. \u0022 versus \" inside
                    // a string). Every field is compared; StateJson remains
                    // an exact string, retaining its real raw-CAS authority.
                    assert_eq!(
                        serde_json::from_str::<Value>(actual).unwrap(),
                        serde_json::from_str::<Value>(expected).unwrap(),
                        "all snapshot fields/raw StateJson {field} at {tag}"
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "real c1 C4/C120/C37/C42/ready path, explicitly isolated MySQL"]
    fn actual_native_c1_return_ready_tcp() {
        let path = std::env::var("CSHARP_TOWN_RETURN_READY_JSON").unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
        let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            source["SourceCommit"],
            "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        let database = std::env::var("RUST_TOWN_RETURN_READY_DATABASE").unwrap();
        assert!(
            database
                .strip_prefix("dnf100_returnready_rust_")
                .is_some_and(
                    |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                )
        );
        let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
        let user = std::env::var("RUST_TOWN_RETURN_READY_SQL_USER")
            .unwrap_or_else(|_| "cn100_audit".into());
        assert!(
            user == "cn100_audit"
                || user
                    .strip_prefix("cn100_returnready_")
                    .is_some_and(|suffix| suffix.len() == 12
                        && suffix
                            .bytes()
                            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
        );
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
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap();
        let mut tested = 0;
        for name in ["signed-0", "signed-37"] {
            let case = source["Cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["Name"] == name)
                .unwrap();
            seed(&mut sql, &case["SelectionInput"]);
            let pending = Arc::new(PendingLogins::default());
            let auth = AuthService::new(store.clone(), pending.clone());
            let now = case["Now"].as_u64().unwrap() * 1000;
            let login=serde_json::to_vec(&serde_json::json!({"account":case["Owner"],"password":"economy-test-only","mac":"aabbccddee73"})).unwrap();
            assert_eq!(auth.login(&login, now).unwrap().status, 200);
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let game = NativeGameServer::start_with_clock(
                listener,
                store.clone(),
                pending,
                NativeGameConfig {
                    public_address: Ipv4Addr::LOCALHOST,
                    relay_port: 20181,
                    roster_slots: 50,
                },
                Arc::new(Clock(now)),
            )
            .unwrap();
            let stream = TcpStream::connect(address).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .unwrap();
            let mut client = Client {
                stream,
                outbound: 0,
                inbound: 0,
            };
            client.frame();
            client.exchange(585, &[&[0u8; 8][..], b"aabbccddee73"].concat(), false);
            client.exchange(8, &[], false);
            let selected = client.exchange(4, &[0, 0], true);
            assert!(
                selected
                    .iter()
                    .any(|frame| frame[..3] == [1, 4, 0] && frame[16] == 1)
            );
            assert!(
                selected.iter().all(|frame| frame[..3] != [0, 137, 7]),
                "C4 itself has no return gauge"
            );
            let bootstrap = client.exchange(120, &[], true);
            assert!(
                bootstrap
                    .iter()
                    .any(|frame| frame[..3] == [1, 16, 0] && frame[16] == 1)
            );
            let loaded = client.exchange(37, &[], true);
            assert!(!loaded.is_empty());
            let exit = client.exchange(42, &[], true);
            assert!(
                exit.iter()
                    .any(|frame| frame[..3] == [1, 42, 0] && frame[16] == 1)
            );
            source_physical(&mut sql, &case["AfterSetup"], "actual C42 before ready");
            let before = physical(&mut sql);
            let actual = client.exchange(1715, &[], true);
            let expected = case["CommandFrames"]
                .as_array()
                .unwrap()
                .iter()
                .chain(case["Frames"].as_array().unwrap())
                .collect::<Vec<_>>();
            compare_tcp(&actual, &expected);
            assert_eq!(
                actual
                    .iter()
                    .filter(|frame| frame[..3] == [0, 137, 7])
                    .count(),
                1
            );
            assert_eq!(
                physical(&mut sql),
                before,
                "return readiness has zero SQL writes"
            );
            source_physical(&mut sql, &case["After"], "after actual ready");
            let repeated = client.exchange(1715, &[], true);
            assert!(repeated.iter().all(|frame| frame[..3] != [0, 137, 7]));
            assert_eq!(
                physical(&mut sql),
                before,
                "repeated readiness has zero SQL writes"
            );
            assert!(
                client.exchange(1929, &[], true).is_empty(),
                "client gauge request remains silent"
            );
            assert_eq!(
                physical(&mut sql),
                before,
                "silent request has zero SQL writes"
            );
            client.exchange(7, &[], false);
            drop(client);
            game.stop();
            tested += 1;
        }
        assert_eq!(tested, 2);
        println!(
            "\nNATIVE_C1_RETURN_READY_TCP_PASS cases=2 gauges=0,37 repeat=true request1929=silent"
        );
    }
}
