use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
};
use dof100_native_host::{
    selection_session::RequestedRoster,
    skill_switch_c1,
    skill_switch_projection::{SwitchLoadout, SwitchPart},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    switch_commands::{self, SwitchScope},
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::io;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn source() -> Value {
    let raw = std::fs::read(std::env::var("CSHARP_SWITCH_C1_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Full"].as_array().unwrap().len(), 43);
    assert_eq!(source["Steps"].as_array().unwrap().len(), 17);
    assert_eq!(source["Faults"].as_array().unwrap().len(), 5);
    source
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn view(value: &Value) -> SwitchLoadout {
    SwitchLoadout {
        skill: value["Skill"].as_u64().unwrap() as u16,
        parts: serde_json::from_value::<Vec<SwitchPart>>(value["Parts"].clone()).unwrap(),
    }
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes([frame[1], frame[2]])
}
fn compare(packets: &[(u8, u16, Vec<u8>)], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(packets.len(), expected.len(), "count {label}");
    for ((class, opcode, body), raw) in packets.iter().zip(expected) {
        let expected = decode(raw);
        assert_eq!(
            (*class, *opcode, body.as_slice()),
            (expected[0], self::opcode(&expected), &expected[16..]),
            "packet {label}"
        );
    }
}
fn tuples(packets: Vec<EntryPacket>) -> Vec<(u8, u16, Vec<u8>)> {
    packets
        .into_iter()
        .map(|p| (p.class, p.opcode, p.body))
        .collect()
}
fn source_snapshot(raw: &Value) -> Value {
    serde_json::from_str(raw.as_str().unwrap()).unwrap()
}
fn selected(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}

#[test]
#[ignore = "actual c1 original switch functions and dispatch; Actions source only"]
fn actual_csharp_c1_switch_full_and_change_sequences() {
    let source = source();
    for case in source["Full"].as_array().unwrap() {
        let view = view(&case["View"]);
        let body = skill_switch_c1::full_switch_body(&view, false);
        assert_eq!(body, decode(&case["Body"]));
        assert_eq!(body.len(), 193);
        assert_eq!(body[2], 38);
        for (target, selector) in body[3..].chunks_exact(5).enumerate() {
            assert_eq!(usize::from(selector[1]), target);
        }
        let legacy = dof100_native_host::skill_switch_projection::inventory_body(&view).unwrap();
        let upgraded = skill_switch_c1::upgrade_legacy_packet(EntryPacket {
            class: 0,
            opcode: 1361,
            body: legacy,
            compressed: false,
        })
        .unwrap();
        assert_eq!(upgraded.len(), if view.skill == 0 { 1 } else { 2 });
        assert_eq!(upgraded.last().unwrap().body, decode(&case["Body"]));
        if view.skill != 0 {
            assert_eq!(upgraded[0].body, decode(&case["ClearBody"]));
        }
        let projected = skill_switch_c1::projected_packet(EntryPacket {
            class: 0,
            opcode: 1361,
            body,
            compressed: false,
        })
        .unwrap();
        assert_eq!(projected.body, decode(&case["Body"]));
    }
    let mut full = 0;
    let mut changed = 0;
    for step in source["Steps"].as_array().unwrap() {
        let op = step["Opcode"].as_u64().unwrap();
        let prior = view(&step["Prior"]);
        let next = view(&step["Active"]);
        let expected = &step["SwitchFrames"];
        let packets = if op == 4 || op == 1421 {
            skill_switch_c1::inventory_packets(&next)
        } else if op != 7
            && !step["SelectedBefore"].is_null()
            && selected(&step["SelectedBefore"])
                .state_json
                .contains("\"skill_switch_cn\"")
        {
            skill_switch_c1::change_packets(&prior, &next).unwrap()
        } else {
            vec![]
        };
        full += packets.iter().filter(|p| p.opcode == 1361).count();
        changed += usize::from(prior.skill != next.skill);
        compare(&tuples(packets), expected, step["Name"].as_str().unwrap());
    }
    assert_eq!(full, 22);
    assert_eq!(changed, 9);
    for delta in source["Deltas"].as_array().unwrap() {
        let prior = view(&delta["Prior"]);
        let next = view(&delta["Next"]);
        if prior.skill == next.skill {
            let packet = skill_switch_c1::change_packets(&prior, &next).unwrap();
            let original = decode(&delta["Body"]);
            if original[0] == 0 {
                assert!(packet.is_empty());
            } else {
                assert_eq!(packet.len(), 1);
                assert_eq!(packet[0].opcode, 1360);
                assert_eq!(packet[0].body, original);
            }
        }
    }
    println!(
        "\nNATIVE_SWITCH_C1_PROJECTION_PASS full=43 steps=17 snapshots=22 targets=38 clear-replay=true legacy-encoder-preserved=true"
    );
}

#[test]
#[ignore = "actual original SendSwitchInventory rejects dense saved archives; Source MySQL witness"]
fn actual_csharp_c1_dense38_sender_rejects_saved_archives() {
    let source = source();
    let cases = source["DenseSend"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        assert_eq!(case["ReadAccepted"], false);
        let row = selected(&case["Role"]);
        let active =
            dof100_native_host::skill_switch_projection::active_switch(&row, 0, false).unwrap();
        assert_eq!(active, SwitchLoadout::default());
        assert_eq!(active, view(&case["Active"]));
        compare(
            &tuples(skill_switch_c1::inventory_packets(&active)),
            &case["Frames"],
            "original dense archive sender fallback",
        );
        assert_eq!(case["Frames"].as_array().unwrap().len(), 1);
    }
    println!(
        "\nNATIVE_SWITCH_C1_DENSE_SEND_PASS cases=2 original-send-empty=true saved-max=25 active38=false"
    );
}

fn seed(sql: &mut Conn, raw: &Value) {
    let before = source_snapshot(raw);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in before["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)", params!{"id"=>&account.id,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in before["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for raw in before["Documents"].as_array().unwrap() {
        let parts: Vec<_> = raw.as_str().unwrap().splitn(3, ':').collect();
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>parts[0],"revision"=>parts[1].parse::<i64>().unwrap(),"payload"=>parts[2]}).unwrap();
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
fn check_physical(sql: &mut Conn, raw: &Value) {
    let expected = source_snapshot(raw);
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    assert_eq!(
        accounts,
        expected["Accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let originals = expected["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), originals.len());
    for (actual, original) in rows.iter().zip(originals) {
        let mut actual: CharacterRecord = serde_json::from_str(actual).unwrap();
        let mut original: CharacterRecord =
            serde_json::from_str(original.as_str().unwrap()).unwrap();
        assert_eq!(actual.state().unwrap(), original.state().unwrap());
        actual.state_json.clear();
        original.state_json.clear();
        assert_eq!(actual, original);
    }
    let world: String = sql
        .query_first("SELECT CONCAT(revision,':',globals_json) FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let (revision, globals) = world.split_once(':').unwrap();
    let (original_revision, original_globals) = expected["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    assert_eq!(revision, original_revision);
    assert_eq!(
        serde_json::from_str::<Value>(globals).unwrap(),
        serde_json::from_str::<Value>(original_globals).unwrap()
    );
    let docs: Vec<String> = sql.query("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").unwrap();
    assert_eq!(
        docs,
        expected["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    );
}

#[test]
#[ignore = "c1 actual C1421 SQL and original failed sends; isolated Actions MySQL"]
fn actual_csharp_c1_switch_commands_sql_and_send_prefixes() {
    let source = source();
    let database = std::env::var("RUST_SWITCH_C1_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_switch_c1_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            "cn100_audit",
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
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let mut commands = 0;
    let mut writes = 0;
    for step in source["Steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["Opcode"] == 1421)
    {
        println!("FIXTURE_CHECKPOINT switch_c1_sql index={commands}");
        seed(&mut sql, &step["Before"]);
        let row = selected(&step["SelectedBefore"]);
        let before = store.account_snapshot(&row.account_id).unwrap();
        let mut authority = RequestedRoster::from_physical(&before, &before.characters[0]).unwrap();
        authority.row = row.clone();
        if step["Fault"] == true {
            sql.query_drop("CREATE TRIGGER switch_c1_rust_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic switch save rejected'").unwrap();
        }
        let body = decode(&step["Body"]);
        let result = switch_commands::execute_c1(
            &store,
            SwitchScope {
                selected: Some(&row),
                authority: Some(&authority),
                account: Some(&row.account_id),
                current: true,
                phase: "Town",
                body: &body,
                now: step["Now"].as_i64().unwrap(),
            },
        )
        .unwrap();
        if step["Fault"] == true {
            sql.query_drop("DROP TRIGGER switch_c1_rust_fault").unwrap();
        }
        writes += usize::from(result.saved.is_some());
        let mut selected = Some(row.clone());
        let mut snapshot = Some(before.clone());
        let mut roster = before.characters.clone();
        let mut packets = Vec::new();
        result
            .publish(
                &mut selected,
                &mut snapshot,
                &mut roster,
                |class, opcode, body| {
                    packets.push((class, opcode, body.to_vec()));
                    Ok(())
                },
            )
            .unwrap();
        compare(&packets, &step["Frames"], step["Name"].as_str().unwrap());
        check_physical(&mut sql, &step["After"]);
        assert_eq!(
            selected.as_ref().unwrap().state().unwrap(),
            self::selected(&step["Selected"]).state().unwrap()
        );
        commands += 1;
    }
    assert_eq!(commands, 7);
    assert_eq!(writes, 4);
    let mut suffixes = 0;
    for step in source["Steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["Opcode"] == 29 || s["Opcode"] == 483)
    {
        seed(&mut sql, &step["After"]);
        let before = selected(&step["SelectedBefore"]);
        let after = selected(&step["Selected"]);
        let mut packets = Vec::new();
        switch_commands::publish_skill_change_c1(
            &store,
            Some(&before),
            Some(&after),
            "Town",
            step["Now"].as_i64().unwrap(),
            |class, opcode, body| {
                packets.push((class, opcode, body.to_vec()));
                Ok(())
            },
        )
        .unwrap();
        compare(
            &packets,
            &step["SwitchFrames"],
            "actual post-command suffix",
        );
        check_physical(&mut sql, &step["After"]);
        suffixes += 1;
    }
    assert_eq!(suffixes, 7);
    for fault in source["Faults"].as_array().unwrap() {
        seed(&mut sql, &fault["Before"]);
        let row = selected(&fault["Selected"]);
        let before = store.account_snapshot(&row.account_id).unwrap();
        let mut authority = RequestedRoster::from_physical(&before, &before.characters[0]).unwrap();
        authority.row = row.clone();
        let result = switch_commands::execute_c1(
            &store,
            SwitchScope {
                selected: Some(&row),
                authority: Some(&authority),
                account: Some(&row.account_id),
                current: true,
                phase: "Town",
                body: &[1],
                now: fault["Now"].as_i64().unwrap(),
            },
        )
        .unwrap();
        assert!(result.saved.is_none());
        let mut selected = Some(row.clone());
        let mut snapshot = Some(before.clone());
        let mut roster = before.characters.clone();
        let mut packets = Vec::new();
        let error = result.publish(
            &mut selected,
            &mut snapshot,
            &mut roster,
            |class, opcode, body| {
                if packets.len() == fault["FailAt"].as_u64().unwrap() as usize {
                    return Err(io::Error::other("synthetic switch send failure"));
                }
                packets.push((class, opcode, body.to_vec()));
                Ok(())
            },
        );
        assert!(error.is_err());
        compare(&packets, &fault["Frames"], "actual original failed prefix");
        assert_eq!(selected, Some(row));
        check_physical(&mut sql, &fault["After"]);
    }
    println!(
        "\nNATIVE_SWITCH_C1_SQL_PASS commands=7 writes=4 suffixes=7 send-failures=5 ack-before-replay=true unchanged=true rollback=true"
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
    sequence: u16,
    inbound: u16,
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
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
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
        packet[11..13].copy_from_slice(&self.sequence.to_le_bytes());
        self.sequence = self.sequence.wrapping_add(1);
        packet[13..].copy_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8], selected: bool) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..1000 {
            let frame = self.frame();
            if frame[0] == 1 && self::opcode(&frame) == 637 {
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
        panic!("missing bounded C637 completion");
    }
}

#[test]
#[ignore = "real c1 C4 C1421 C29 C483 TCP sequence; Actions MySQL only"]
fn actual_native_c1_switch_sequences_tcp() {
    let source = source();
    let database = std::env::var("RUST_SWITCH_C1_TCP_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_switch_c1_tcp_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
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
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let steps = source["Steps"].as_array().unwrap();
    seed(&mut sql, &steps[0]["Before"]);
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = steps[0]["Now"].as_u64().unwrap() * 1000;
    let login = decode(&source["LoginBody"]);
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
        sequence: 0,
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
    let mut c4 = 0;
    let mut commands = 0;
    for (index, step) in steps.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT switch_c1_tcp index={index}");
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let revision = store.world_revision().unwrap();
        if step["Fault"] == true {
            sql.query_drop("CREATE TRIGGER switch_c1_tcp_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic switch save rejected'").unwrap();
        }
        let frames = client.exchange(opcode, &decode(&step["Body"]), opcode != 7);
        if step["Fault"] == true {
            sql.query_drop("DROP TRIGGER switch_c1_tcp_fault").unwrap();
        }
        if opcode == 4 || opcode == 7 {
            if opcode == 4 {
                assert!(
                    frames
                        .iter()
                        .any(|f| f[0] == 1 && self::opcode(f) == 4 && f[16] == 1)
                );
                c4 += 1;
            }
            let switches = frames
                .into_iter()
                .filter(|f| f[0] == 0 && matches!(self::opcode(f), 1360 | 1361))
                .map(|f| (f[0], self::opcode(&f), f[16..].to_vec()))
                .collect::<Vec<_>>();
            compare(
                &switches,
                &step["SwitchFrames"],
                "C4 scoped full switch substream",
            );
        } else {
            let packets = frames
                .into_iter()
                .map(|f| (f[0], self::opcode(&f), f[16..].to_vec()))
                .collect::<Vec<_>>();
            compare(&packets, &step["Frames"], step["Name"].as_str().unwrap());
            let before = source_snapshot(&step["Before"]);
            let after = source_snapshot(&step["After"]);
            let revision_of = |value: &Value| {
                value["World"][0]
                    .as_str()
                    .unwrap()
                    .split_once(':')
                    .unwrap()
                    .0
                    .parse::<i64>()
                    .unwrap()
            };
            assert_eq!(
                store.world_revision().unwrap() - revision,
                revision_of(&after) - revision_of(&before)
            );
            let actual = store
                .characters(login_data["account"].as_str().unwrap())
                .unwrap()
                .remove(0)
                .state()
                .unwrap();
            let original = selected(&step["Selected"]).state().unwrap();
            for key in ["skills", "sp_spent", "skill_switch_cn"] {
                assert_eq!(
                    actual.get(key),
                    original.get(key),
                    "source persisted field {key}"
                );
            }
        }
        commands += 1;
    }
    assert_eq!(commands, 17);
    assert_eq!(c4, 2);
    drop(client);
    server.stop();
    println!(
        "\nNATIVE_SWITCH_C1_TCP_PASS commands=17 c4=2 c1421=7 suffixes=7 targets=38 repeat=true rollback=true"
    );
}
