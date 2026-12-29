use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    premium_state::PremiumView,
    skill_edit::{self, SkillEditScope},
    skills::{NativeTpCatalog, skill19_body},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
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
    let bytes =
        std::fs::read(std::env::var("CSHARP_SKILL_COMMAND_WHITESPACE_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 14);
    source
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn snapshot(value: &Value) -> Value {
    serde_json::from_str(value.as_str().unwrap()).unwrap()
}
fn database(variable: &str, prefix: &str) -> (Arc<NativeMysqlStore>, Conn) {
    let name = std::env::var(variable).unwrap();
    assert!(
        name.strip_prefix(prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            "cn100_audit",
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    (Arc::new(store), sql)
}
fn seed(sql: &mut Conn, input: &Value) {
    let input = snapshot(input);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in input["Accounts"].as_array().unwrap().iter().enumerate() {
        let record: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&record.id,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in input["Characters"].as_array().unwrap().iter().enumerate() {
        let record: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>record.id,"owner"=>&record.account_id,"slot"=>record.slot,"name"=>&record.name,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for raw in input["Documents"].as_array().unwrap() {
        let parts: Vec<_> = raw.as_str().unwrap().splitn(3, ':').collect();
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>parts[0],"revision"=>parts[1].parse::<i64>().unwrap(),"payload"=>parts[2]}).unwrap();
    }
    let (revision, globals) = input["World"][0].as_str().unwrap().split_once(':').unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision.parse::<i64>().unwrap(),"globals"=>globals},
    )
    .unwrap();
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    let mut actual = actual.clone();
    let mut expected = expected.clone();
    actual.state_json.clear();
    expected.state_json.clear();
    assert_eq!(actual, expected);
}
fn physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let world: Vec<String> = sql
        .query("SELECT CONCAT(revision,':',globals_json) FROM cn100_world")
        .unwrap();
    let docs: Vec<String> = sql.query("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").unwrap();
    serde_json::json!({"Accounts":accounts,"Characters":rows,"World":world,"Documents":docs})
}
fn check_physical(sql: &mut Conn, expected: &Value) {
    let expected = snapshot(expected);
    let actual = physical(sql);
    assert_eq!(actual["Accounts"], expected["Accounts"]);
    assert_eq!(actual["Documents"], expected["Documents"]);
    let rows = actual["Characters"].as_array().unwrap();
    let originals = expected["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), originals.len());
    for (actual, expected) in rows.iter().zip(originals) {
        same_row(
            &serde_json::from_str(actual.as_str().unwrap()).unwrap(),
            &serde_json::from_str(expected.as_str().unwrap()).unwrap(),
        );
    }
    let (rev, raw) = actual["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    let (original_rev, original) = expected["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    assert_eq!(rev, original_rev);
    assert_eq!(
        serde_json::from_str::<Value>(raw).unwrap(),
        serde_json::from_str::<Value>(original).unwrap()
    );
}
fn panel(store: &NativeMysqlStore, row: &CharacterRecord, now: i64) -> Vec<u8> {
    let globals = store.world_globals().unwrap();
    let contract = PremiumView::read(&globals, &row.account_id)
        .unwrap()
        .skill_contract(now);
    skill19_body(row, NativeTpCatalog::pinned().unwrap(), contract).unwrap()
}

#[test]
#[ignore = "original C331 signed legacy command dictionaries; isolated MySQL"]
fn actual_csharp_whitespace_command_replacement_sql_and_ack_failure() {
    let source = source();
    let (store, mut sql) = database(
        "RUST_SKILL_COMMAND_WHITESPACE_DATABASE",
        "dnf100_skill_command_whitespace_rust_",
    );
    let mut writes = 0;
    let mut rejected = 0;
    let mut failed_sends = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        println!("FIXTURE_CHECKPOINT skill_command_sql index={index}");
        seed(&mut sql, &case["Before"]);
        let before_raw = physical(&mut sql);
        let owner = case["Owner"].as_str().unwrap();
        let before = store.account_snapshot(owner).unwrap();
        let selected: Option<CharacterRecord> =
            serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
        let now = case["Now"].as_i64().unwrap();
        if let Some(row) = &selected {
            assert_eq!(panel(&store, row, now), decode(&case["BeforePanel"]));
        }
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER legacy_command_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic command save rejected'").unwrap();
        }
        let body = decode(&case["Body"]);
        let result = skill_edit::execute_scoped(
            &store,
            SkillEditScope {
                row: selected.as_ref(),
                account: Some(owner),
                phase: case["Mode"].as_str().unwrap(),
                opcode: 331,
                body: &body,
                now,
                selected_snapshot: Some(&before),
            },
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER legacy_command_fault").unwrap();
        }
        assert_eq!(result.saved.is_some(), case["Write"].as_bool().unwrap());
        assert_eq!(result.ack[0], u8::from(case["Success"].as_bool().unwrap()));
        writes += usize::from(result.saved.is_some());
        rejected += usize::from(result.ack[0] == 0);
        let mut selected = selected;
        let mut cached = Some(before.clone());
        let mut roster = before.characters.clone();
        let mut packets = Vec::new();
        let outcome = result.publish(&mut selected, &mut cached, &mut roster, |ack| {
            check_physical(&mut sql, &case["After"]);
            if case["SendFault"] == true {
                return Err(io::Error::other("synthetic command ACK failure"));
            }
            packets.push(ack.to_vec());
            Ok(())
        });
        assert_eq!(outcome.is_err(), case["SendFault"].as_bool().unwrap());
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(packets.len(), frames.len());
        for (ack, original) in packets.iter().zip(frames) {
            let frame = decode(original);
            assert_eq!(&frame[..3], &[1, 75, 1]);
            assert_eq!(ack, &frame[16..]);
        }
        let expected: Option<CharacterRecord> =
            serde_json::from_value(case["Selected"].clone()).unwrap();
        match (&selected, &expected) {
            (Some(actual), Some(expected)) => same_row(actual, expected),
            (None, None) => {}
            _ => panic!("Source selection presence"),
        }
        if let Some(row) = &selected {
            assert_eq!(panel(&store, row, now), decode(&case["AfterPanel"]));
        }
        check_physical(&mut sql, &case["After"]);
        if case["Write"] == false {
            assert_eq!(
                physical(&mut sql),
                before_raw,
                "no-op/rejection keeps exact physical bytes"
            );
        }
        failed_sends += usize::from(case["SendFault"] == true);
    }
    assert_eq!((writes, rejected, failed_sends), (7, 2, 1));
    println!(
        "NATIVE_SKILL_COMMAND_WHITESPACE_SQL_PASS cases=14 writes=7 rejected=2 send-failures=1 ascii-whitespace=true conserved=true"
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
    sent: u16,
    received: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut header = [0; 16];
        self.stream.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&header);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 0 {
            assert_eq!(
                &frame[7..11],
                &dof100_wire::checksum(&frame[11..]).to_le_bytes()
            );
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.received
            );
            self.received = self.received.wrapping_add(1);
        } else {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let size = 13 + body.len();
        let mut frame = vec![0; size];
        frame[0] = 1;
        frame[1..3].copy_from_slice(&opcode.to_le_bytes());
        frame[3..7].copy_from_slice(&(size as u32).to_le_bytes());
        frame[11..13].copy_from_slice(&self.sent.to_le_bytes());
        self.sent = self.sent.wrapping_add(1);
        frame[13..].copy_from_slice(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8], selected: bool) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..1000 {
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
        panic!("bounded C637 command completion missing");
    }
}
fn check_panel(client: &mut Client, expected: &Value) {
    if expected.is_null() {
        return;
    }
    let frames = client.exchange(485, &[], true);
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0][..3], &[0, 19, 0]);
    assert_eq!(frames[0][16..], decode(expected));
}

#[test]
#[ignore = "actual C4 to signed legacy C331 replacement and reselect; isolated MySQL"]
fn actual_native_whitespace_command_replacement_tcp() {
    let source = source();
    let (store, mut sql) = database(
        "RUST_SKILL_COMMAND_WHITESPACE_TCP_DATABASE",
        "dnf100_skill_command_whitespace_tcp_",
    );
    let cases = source["Cases"].as_array().unwrap();
    let mut owners = Vec::new();
    let mut requests = 0;
    let mut reopens = 0;
    for case in cases.iter().filter(|c| c["SendFault"] == false) {
        let owner = case["Owner"].as_str().unwrap();
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    }
    for (index, owner) in owners.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT skill_command_tcp index={index}");
        let steps: Vec<_> = cases.iter().filter(|c| c["Owner"] == *owner).collect();
        let first = steps[0];
        seed(&mut sql, &first["EntryInput"]);
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let now = first["Now"].as_u64().unwrap() * 1000;
        let login = decode(&first["LoginBody"]);
        let login_data: Value = serde_json::from_slice(&login).unwrap();
        assert_eq!(auth.login(&login, now).unwrap().status, 200);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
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
            sent: 0,
            received: 0,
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
        assert!(
            client
                .exchange(4, &[0, 0], true)
                .iter()
                .any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
            "normal C4 admits signed legacy map"
        );
        for setup in first["Setup"].as_array().unwrap() {
            let op = setup["Opcode"].as_u64().unwrap() as u16;
            client.exchange(op, &decode(&setup["Body"]), op != 7);
        }
        for case in steps {
            check_panel(&mut client, &case["BeforePanel"]);
            let before = physical(&mut sql);
            let revision = store.world_revision().unwrap();
            let state_before = store.characters(owner).unwrap().remove(0).state().unwrap();
            if case["Fault"] == true {
                sql.query_drop("CREATE TRIGGER command_tcp_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic command save rejected'").unwrap();
            }
            let frames =
                client.exchange(331, &decode(&case["Body"]), case["Mode"] != "CharacterList");
            if case["Fault"] == true {
                sql.query_drop("DROP TRIGGER command_tcp_fault").unwrap();
            }
            let originals = case["Frames"].as_array().unwrap();
            assert_eq!(frames.len(), originals.len());
            for (actual, original) in frames.iter().zip(originals) {
                let original = decode(original);
                assert_eq!(&actual[..3], &original[..3]);
                assert_eq!(&actual[16..], &original[16..]);
            }
            assert_eq!(
                store.world_revision().unwrap() - revision,
                i64::from(case["Write"] == true)
            );
            if case["Write"] == false {
                assert_eq!(physical(&mut sql), before);
            }
            let after = physical(&mut sql);
            assert_eq!(after["Accounts"], before["Accounts"]);
            assert_eq!(after["Documents"], before["Documents"]);
            let globals = |v: &Value| {
                serde_json::from_str::<Value>(
                    v["World"][0].as_str().unwrap().split_once(':').unwrap().1,
                )
                .unwrap()
            };
            assert_eq!(globals(&after), globals(&before));
            let state_after = store.characters(owner).unwrap().remove(0).state().unwrap();
            if !case["Selected"].is_null() {
                assert_eq!(
                    state_after.get("skill_commands"),
                    row(&case["Selected"])
                        .state()
                        .unwrap()
                        .get("skill_commands")
                );
            }
            let mut old_fields = state_before.as_object().unwrap().clone();
            old_fields.remove("skill_commands");
            let mut new_fields = state_after.as_object().unwrap().clone();
            new_fields.remove("skill_commands");
            assert_eq!(new_fields, old_fields);
            check_panel(&mut client, &case["AfterPanel"]);
            requests += 1;
        }
        if first["Mode"] == "Town" {
            client.exchange(7, &[], false);
            assert!(
                client
                    .exchange(4, &[0, 0], true)
                    .iter()
                    .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
            );
            let last = cases.iter().rev().find(|c| c["Owner"] == *owner).unwrap();
            check_panel(&mut client, &last["AfterPanel"]);
            reopens += 1;
        }
        drop(client);
        server.stop();
    }
    assert_eq!((owners.len(), requests, reopens), (8, 13, 6));
    println!(
        "NATIVE_SKILL_COMMAND_WHITESPACE_TCP_PASS owners=8 requests=13 reselect=6 ascii-whitespace=true repeats=true rollback=true"
    );
}
