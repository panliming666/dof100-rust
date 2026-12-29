use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
};
use dof100_native_host::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    skill_switch_projection::{self, SwitchLoadout, SwitchPart},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_login_ready,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_TOWN_LOGIN_READY_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 21);
    source
}

fn physical(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|query| sql.query(query).unwrap()).collect()
}

fn seed(sql: &mut Conn, raw: &Value) {
    let before: Value = serde_json::from_str(raw.as_str().unwrap()).unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in before["Accounts"].as_array().unwrap().iter().enumerate() {
        let raw = account.as_str().unwrap();
        let account: AccountRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)", params! {"id"=>&account.id,"ordinal"=>ordinal,"row"=>raw}).unwrap();
    }
    for (ordinal, row) in before["Characters"].as_array().unwrap().iter().enumerate() {
        let raw = row.as_str().unwrap();
        let row: CharacterRecord = serde_json::from_str(raw).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)", params! {"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal,"row"=>raw}).unwrap();
    }
    for row in before["Documents"].as_array().unwrap() {
        let parts: Vec<_> = row.as_str().unwrap().splitn(3, ':').collect();
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:raw)", params! {"key"=>parts[0],"revision"=>parts[1].parse::<i64>().unwrap(),"raw"=>parts[2]}).unwrap();
    }
    let (revision, globals) = before["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision.parse::<i64>().unwrap(),"globals"=>globals},
    )
    .unwrap();
}

#[test]
#[ignore = "actual c1 first TownReady and isolated MySQL; GitHub Actions only"]
fn actual_csharp_first_town_ready_zero_sql_and_send_boundaries() {
    let source = source();
    let database = std::env::var("RUST_TOWN_READY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_town_ready_rust_")
            .is_some_and(
                |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
            )
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let _store = NativeMysqlStore::initialize_empty(config).unwrap();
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
    let mut eligible = 0;
    let mut failures = 0;
    let mut selectors = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        println!("FIXTURE_CHECKPOINT town_ready_case index={index}");
        seed(&mut sql, &case["Before"]);
        let before = physical(&mut sql);
        assert_eq!(
            case["Before"], case["After"],
            "Source zero write case={index}"
        );
        let row: Option<CharacterRecord> =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        let mut marker: Option<i64> =
            serde_json::from_value(case["BeforeRuntime"]["TownLoginReadySince"].clone()).unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let run = town_login_ready::begin(
            &mut marker,
            row.is_some(),
            case["BeforeRuntime"]["Phase"].as_str().unwrap(),
            case["BeforeRuntime"]["TownAvatarRefreshPending"]
                .as_bool()
                .unwrap(),
            opcode,
        );
        let mut sent = Vec::new();
        let failure = case["FailAfter"].as_i64().unwrap();
        let mut result = Ok(());
        if run {
            eligible += 1;
            let row = row.as_ref().unwrap();
            let facts = &case["Actor"];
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
            result = town_login_ready::publish(
                row,
                case["Now"].as_i64().unwrap(),
                |detail| {
                    if detail {
                        detailed_actor(row, &context, true, case["Now"].as_i64().unwrap())
                    } else {
                        scene_actor(row, &context, case["Now"].as_i64().unwrap())
                    }
                },
                || {
                    let active = skill_switch_projection::active_switch(
                        row,
                        case["Now"].as_i64().unwrap(),
                        case["GrowthContract"].as_bool().unwrap(),
                    )?;
                    let expected = SwitchLoadout {
                        skill: case["Loadout"]["Skill"].as_u64().unwrap() as u16,
                        parts: serde_json::from_value::<Vec<SwitchPart>>(
                            case["Loadout"]["Parts"].clone(),
                        )
                        .unwrap(),
                    };
                    assert_eq!(active, expected, "reuse existing ActiveSwitch case={index}");
                    Ok(active)
                },
                |packet| {
                    assert!(marker.is_none(), "one-shot marker before every send");
                    if sent.len() as i64 == failure {
                        return Err(StoreError::Unavailable);
                    }
                    if packet.opcode == 1361 {
                        assert_eq!(packet.body.len(), 193);
                        selectors += 1;
                    }
                    sent.push((packet.class, packet.opcode, packet.body));
                    Ok(())
                },
            );
        }
        assert_eq!(result.is_err(), !case["Error"].is_null(), "case={index}");
        assert_eq!(
            marker,
            serde_json::from_value::<Option<i64>>(
                case["AfterRuntime"]["TownLoginReadySince"].clone()
            )
            .unwrap(),
            "case={index}"
        );
        assert_eq!(
            case["BeforeRuntime"]["TownAvatarRefreshPending"],
            case["AfterRuntime"]["TownAvatarRefreshPending"]
        );
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(sent.len(), frames.len(), "case={index}");
        for ((class, opcode, body), frame) in sent.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(
                (*class, *opcode, body.as_slice()),
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    &frame[16..]
                ),
                "case={index}"
            );
        }
        assert_eq!(physical(&mut sql), before, "Rust zero write case={index}");
        failures += usize::from(failure >= 0);
    }
    assert_eq!(eligible, 14);
    assert_eq!(failures, 10);
    assert!(selectors >= 3);
    println!(
        "\nNATIVE_TOWN_LOGIN_READY_SOURCE_SQL_PASS cases=21 eligible=14 send-failures=10 zero-sql=true full-targets=38"
    );
}

struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 0 {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                &frame[7..11],
                &dof100_wire::checksum(&frame[11..]).to_le_bytes()
            );
        } else {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let size = 13 + body.len();
        let mut packet = vec![0; size];
        packet[0] = 1;
        packet[1..3].copy_from_slice(&opcode.to_le_bytes());
        packet[3..7].copy_from_slice(&(size as u32).to_le_bytes());
        packet[11..13].copy_from_slice(&self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet[13..].copy_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8], selected: bool) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[..3] == [1, 125, 2] {
                assert_eq!(
                    &frame[16..],
                    if selected {
                        &[0, 1, 0][..]
                    } else {
                        &[1, 0][..]
                    }
                );
                return frames;
            }
            frames.push(frame);
        }
        panic!("native first-ready barrier missing");
    }
}

fn compare_tcp(actual: &[Vec<u8>], expected: &[&Value]) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "actual packet kinds {:?}; source packet kinds {:?}",
        actual
            .iter()
            .map(|frame| (frame[0], u16::from_le_bytes([frame[1], frame[2]])))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|frame| {
                let f = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (f[0], u16::from_le_bytes([f[1], f[2]]))
            })
            .collect::<Vec<_>>()
    );
    for (actual, expected) in actual.iter().zip(expected) {
        let mut expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
        assert_eq!(actual[15], expected[15], "original compression flag");
        if expected[15] == 0 {
            expected[11..13].copy_from_slice(&actual[11..13]);
            let checksum = dof100_wire::checksum(&expected[11..]);
            expected[7..11].copy_from_slice(&checksum.to_le_bytes());
        } else {
            assert_eq!(&actual[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
            assert_eq!(&actual[..3], &expected[..3]);
            assert_eq!(
                u32::from_le_bytes(expected[3..7].try_into().unwrap()) as usize,
                expected.len()
            );
            let inflate = |frame: &[u8]| {
                let mut output = Vec::new();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .take(1_048_577)
                    .read_to_end(&mut output)
                    .unwrap();
                assert!(output.len() <= 1_048_576);
                output
            };
            assert_eq!(
                inflate(actual),
                inflate(&expected),
                "entire original inflated body"
            );
            continue;
        }
        assert_eq!(actual, &expected);
    }
}

#[test]
#[ignore = "real native C4 marker and first-ready TCP; isolated Actions MySQL only"]
fn actual_native_first_town_ready_tcp_and_repeat() {
    let source = source();
    let database = std::env::var("RUST_TOWN_READY_TCP_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_town_ready_tcp_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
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
    let mut tested = 0;
    for case in source["Cases"].as_array().unwrap().iter().filter(|case| {
        case["Mode"] == "ready"
            && case["FailAfter"] == -1
            && !case["BeforeRuntime"]["TownLoginReadySince"].is_null()
    }) {
        println!("FIXTURE_CHECKPOINT town_ready_tcp index={tested}");
        seed(&mut sql, &case["SelectionInput"]);
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let now = case["Now"].as_u64().unwrap() * 1000;
        let login = STANDARD
            .decode(case["LoginBody"].as_str().unwrap())
            .unwrap();
        let login_data: Value = serde_json::from_slice(&login).unwrap();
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
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let mut client = Client {
            stream,
            outbound: 0,
            inbound: 0,
        };
        client.frame();
        client.exchange(
            585,
            &[
                &[0u8; 8][..],
                login_data["mac"].as_str().unwrap().as_bytes(),
            ]
            .concat(),
            false,
        );
        client.exchange(8, &[], false);
        let selected = client.exchange(4, &[0, 0], true);
        assert!(
            selected
                .iter()
                .any(|frame| frame[..3] == [1, 4, 0] && frame[16] == 1),
            "normal C4 prerequisite"
        );
        let before = physical(&mut sql);
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let actual = client.exchange(opcode, &body, true);
        let expected: Vec<_> = case["CommandFrames"]
            .as_array()
            .unwrap()
            .iter()
            .chain(case["Frames"].as_array().unwrap())
            .collect();
        println!("FIXTURE_CHECKPOINT town_ready_first index={tested}");
        compare_tcp(&actual, &expected);
        assert_eq!(physical(&mut sql), before, "first-ready zero SQL");
        let repeated = client.exchange(opcode, &body, true);
        let repeat_source = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|repeat| {
                repeat["Kind"] == case["Kind"]
                    && repeat["Name"].as_str().unwrap().ends_with("-repeat")
            })
            .unwrap();
        assert!(repeat_source["BeforeRuntime"]["TownLoginReadySince"].is_null());
        let command: Vec<_> = repeat_source["CommandFrames"]
            .as_array()
            .unwrap()
            .iter()
            .chain(repeat_source["Frames"].as_array().unwrap())
            .collect();
        println!("FIXTURE_CHECKPOINT town_ready_repeat index={tested}");
        compare_tcp(&repeated, &command);
        assert_eq!(physical(&mut sql), before, "repeated readiness zero SQL");
        client.exchange(7, &[], false);
        let before_unselected = physical(&mut sql);
        assert!(client.exchange(1715, &[], false).is_empty());
        assert_eq!(
            physical(&mut sql),
            before_unselected,
            "unselected heartbeat zero SQL"
        );
        drop(client);
        game.stop();
        tested += 1;
    }
    assert_eq!(tested, 4);
    println!(
        "\nNATIVE_TOWN_LOGIN_READY_TCP_PASS cases=4 marker-from-c4=true repeat=true unselected=true zero-sql=true full-targets=38"
    );
}
