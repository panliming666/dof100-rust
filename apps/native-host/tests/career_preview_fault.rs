use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::store::{
    AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::{self, Write};
#[path = "support/entry_frame.rs"]
mod entry_frame;

fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap()
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> CharacterRecord {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for doc in case["BeforeDocuments"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Raw"].as_str().unwrap()}).unwrap();
    }
    let character = row(&case["PhysicalBefore"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    let sibling = row(&case["Sibling"]);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,1,:row)",params!{"id"=>sibling.id,"owner"=>&sibling.account_id,"slot"=>sibling.slot,"name"=>&sibling.name,"row"=>serde_json::to_string(&sibling).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn documents(sql: &mut Conn) -> Value {
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Value::Array(
        docs.into_iter()
            .map(|(key, revision, payload)| json!({"Key":key,"Revision":revision,"Raw":payload}))
            .collect(),
    )
}
fn compare(packets: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        packets.len(),
        expected.len(),
        "{label} actual={:?} source={:?}",
        packets
            .iter()
            .map(|p| (p[0], opcode(p)))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|p| {
                let p = decode(p);
                (p[0], opcode(&p))
            })
            .collect::<Vec<_>>()
    );
    for (index, (p, e)) in packets.iter().zip(expected).enumerate() {
        let e = decode(e);
        let mut p = p.clone();
        assert_eq!(p[..3], e[..3], "{label} packet {index}");
        assert_eq!(
            dof100_wire::checksum(&p[11..]),
            u32::from_le_bytes(p[7..11].try_into().unwrap()),
            "{label} frame checksum"
        );
        assert_eq!(
            dof100_wire::checksum(&e[11..]),
            u32::from_le_bytes(e[7..11].try_into().unwrap()),
            "{label} source frame checksum"
        );
        if p[0] == 0 && opcode(&p) == 29 {
            for frame in [&p, &e] {
                assert_eq!(frame.len(), 39);
                assert!(u32::from_le_bytes(frame[19..23].try_into().unwrap()) < i32::MAX as u32);
            }
            assert_eq!(&p[19..23], &e[19..23], "source deterministic map seed");
        }
        // Actual C4 fixture starts with a real login/roster transport while
        // source is an already authenticated connection. Only normalize the
        // transport sequence and independently verified checksum.
        assert_eq!(
            &p[13..16],
            &e[13..16],
            "{label} reserved/compression header"
        );
        p[11..13].copy_from_slice(&e[11..13]);
        let checksum = dof100_wire::checksum(&p[11..]);
        p[7..11].copy_from_slice(&checksum.to_le_bytes());
        entry_frame::compare_entry_frame(p, e, &format!("{label} packet {index}"));
    }
}
fn invariant(before: &CharacterRecord, after: &CharacterRecord, location: bool) {
    let mut b = before.state().unwrap();
    let mut a = after.state().unwrap();
    if location {
        b.as_object_mut().unwrap().remove("last_public_town");
        a.as_object_mut().unwrap().remove("last_public_town");
    }
    assert_eq!(b, a);
    let mut copy = after.clone();
    copy.state_json = before.state_json.clone();
    assert_eq!(&copy, before);
}

#[test]
#[ignore = "actual pinned CSharp career preview source failure matrix and real writer/MySQL; Actions only"]
fn actual_csharp_career_preview_fault() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CAREER_PREVIEW_FAULT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_CAREER_PREVIEW_FAULT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_career_preview_fault_rust_")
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
    let mut sql = connect(&database, &password);
    let mut covered = std::collections::BTreeMap::<String, Vec<u64>>::new();
    let mut faults = 0;
    for case in source["Cases"].as_array().unwrap() {
        let name = case["Name"].as_str().unwrap();
        let at = case["FailAt"].as_u64().unwrap();
        eprintln!("career preview source {name} fail-at={at}");
        run_fault(&mut sql, &store, &account, case);
        covered.entry(name.to_owned()).or_default().push(at);
        faults += usize::from(at > 0);
    }
    let counts = source["Counts"].as_object().unwrap();
    assert_eq!(counts.len(), 9);
    for (name, count) in counts {
        assert_eq!(
            covered[name],
            (0..=count.as_u64().unwrap()).collect::<Vec<_>>(),
            "every actual source send {name}"
        );
    }
    assert!(faults >= 50);
    println!(
        "NATIVE_CAREER_PREVIEW_FAULT_PASS faults={faults} routes={} real-writer=actual source-SQL=actual",
        counts.len()
    );
}
#[derive(Default)]
struct FaultWriter {
    fail_at: usize,
    attempts: Vec<Vec<u8>>,
    frames: Vec<Vec<u8>>,
}
impl Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempts.push(bytes.to_vec());
        if self.attempts.len() == self.fail_at {
            return Err(io::Error::other("fixture preview transport failure"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
type Runtime = dof100_native_host::room_loading::RoomRuntime;
fn source_runtime(value: &Value) -> Runtime {
    let mut base = serde_json::to_value(Runtime::default()).unwrap();
    for (key, item) in value.as_object().unwrap() {
        if base.get(key).is_some() {
            base[key] = item.clone();
        }
    }
    let mut runtime: Runtime = serde_json::from_value(base).unwrap();
    runtime.cards.card_scroll_ready = value["CardScrollReady"].as_bool().unwrap();
    runtime.cards.card_layout_ready = value["CardLayoutReady"].as_bool().unwrap();
    assert_eq!(value["GroundDropCount"], 0);
    runtime
}
fn compare_runtime(runtime: &Runtime, expected: &Value) {
    let actual = serde_json::to_value(runtime).unwrap();
    for (key, value) in expected.as_object().unwrap() {
        let projected = match key.as_str() {
            "CardScrollReady" => json!(runtime.cards.card_scroll_ready),
            "CardLayoutReady" => json!(runtime.cards.card_layout_ready),
            "GroundDropCount" => json!(runtime.ground_drops.len()),
            _ => actual
                .get(key)
                .unwrap_or_else(|| panic!("Unknown source runtime field {key}"))
                .clone(),
        };
        assert_eq!(&projected, value, "source runtime {key}");
    }
}
fn run_fault(sql: &mut Conn, store: &NativeMysqlStore, account: &AccountRecord, case: &Value) {
    use dof100_native_host::{
        adventure::NativeAdventureProfile,
        career_preview::{self as preview, Action},
        town_entry::EntryPacket,
        town_movement::resume,
    };
    use dof100_wire::{MessageKey, NativeServerWriter};
    let character = seed(sql, account, case);
    let op = case["Opcode"].as_u64().unwrap() as u16;
    let body = decode(&case["Body"]);
    let now = case["Now"].as_i64().unwrap();
    let fail_at = case["FailAt"].as_u64().unwrap() as usize;
    let expected_attempts = case["Attempted"].as_array().unwrap();
    let mut runtime = source_runtime(&case["BeforeRuntime"]);
    let action = preview::route(&runtime, true, 0, false, op, &body);
    let mut snapshot = store.account_snapshot(&account.id).unwrap();
    let mut selected = character;
    // Same original store-backed town-resume helper as the host. A direct
    // source fixture starts from its pre-command physical selected row.
    if action == Action::Exit {
        preview::exit(&mut runtime);
    }
    if matches!(action, Action::Enter | Action::Exit) {
        let mut state = resume::State {
            snapshot,
            selected: Some(selected),
            runtime: resume::Runtime {
                phase: runtime.phase.clone(),
                position: resume::Position {
                    town: runtime.town,
                    area: runtime.area,
                    x: runtime.x,
                    y: runtime.y,
                    dir: runtime.dir,
                },
                in_login_room: runtime.in_login_room,
                seria_entry_town: runtime.seria_entry_town,
            },
        };
        let outcome = resume::remember(
            store,
            resume::TownResumeCatalog::pinned().unwrap(),
            &mut state,
            resume::Policy {
                channel_type: 22,
                special_run_kind: 0,
                blade_restricted: false,
            },
            true,
            now,
        )
        .unwrap();
        assert_ne!(outcome, resume::RememberOutcome::CommitOutcomeUnknown);
        runtime.in_login_room = state.runtime.in_login_room;
        runtime.seria_entry_town = state.runtime.seria_entry_town;
        snapshot = state.snapshot;
        selected = state.selected.unwrap();
    }
    if action == Action::Enter {
        preview::enter(&mut runtime);
    }
    let adventure = NativeAdventureProfile::from_snapshot(&snapshot, now).unwrap();
    let actor = dof100_native_host::ordinary3_exit_session::actor(
        &snapshot,
        &selected,
        &adventure.name,
        adventure.level,
        now,
        (0, 0),
    )
    .unwrap();
    let source_map_draw = expected_attempts.iter().find_map(|a| {
        let packet = decode(&a["Packet"]);
        (opcode(&packet) == 29).then(|| u32::from_le_bytes(packet[19..23].try_into().unwrap()))
    });
    let rand = source_map_draw.unwrap_or(100);
    let seed_draws = std::cell::Cell::new(0usize);
    let mut writer = NativeServerWriter::new(FaultWriter {
        fail_at,
        ..FaultWriter::default()
    });
    let attempts = std::cell::Cell::new(0usize);
    let mode1_seen = std::cell::Cell::new(false);
    let mut publish = |runtime: &Runtime, packet: EntryPacket| {
        let expected = &expected_attempts[attempts.get()];
        compare_runtime(runtime, &expected["Runtime"]);
        let actual = store.account_snapshot(&account.id).unwrap();
        invariant(
            &row(&expected["Physical"]),
            actual
                .characters
                .iter()
                .find(|r| r.id == selected.id)
                .unwrap(),
            false,
        );
        assert_eq!(actual.globals, expected["Globals"]);
        assert_eq!(actual.revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(documents(sql), expected["Documents"]);
        attempts.set(attempts.get() + 1);
        writer.write_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            &packet.body,
            packet.compressed,
        )
    };
    let result = (|| -> io::Result<()> {
        match action {
            Action::Selector => {
                for packet in preview::selector() {
                    publish(&runtime, packet)?;
                }
            }
            Action::Enter => {
                for packet in preview::entry_head(selected.id) {
                    publish(&runtime, packet)?;
                }
                preview::publish_entry_after_head(
                    &mut runtime,
                    &snapshot,
                    &selected,
                    &actor,
                    now,
                    || {
                        seed_draws.set(seed_draws.get() + 1);
                        Ok(rand)
                    },
                    &mut publish,
                )?;
            }
            Action::Load => preview::publish_load(&mut runtime, &mut publish)?,
            Action::State => publish(&runtime, preview::actor_state(selected.id, &body))?,
            Action::Reject => publish(&runtime, preview::rejection(op))?,
            Action::Exit => {
                preview::publish_return_location(&mut runtime, &selected, &mut publish)?;
                preview::publish_exit_profile(
                    &snapshot,
                    &selected,
                    &actor,
                    now,
                    || {
                        assert_eq!(attempts.get(), 4);
                        mode1_seen.set(true);
                        Ok(())
                    },
                    |packet| publish(&runtime, packet),
                )?;
            }
            _ => panic!("Unexpected source fault route {action:?}"),
        }
        Ok(())
    })();
    let failed = fail_at != 0;
    assert_eq!(
        result.is_err(),
        failed,
        "source failure C{op} #{fail_at}: {result:?}"
    );
    assert_eq!(writer.failed(), failed);
    assert_eq!(case["TransportFailed"], failed);
    assert_eq!(attempts.get(), expected_attempts.len());
    assert_eq!(
        seed_draws.get(),
        usize::from(source_map_draw.is_some()),
        "original seed only after N28"
    );
    assert_eq!(mode1_seen.get(), op == 42 && (fail_at == 0 || fail_at >= 5));
    compare_runtime(&runtime, &case["Runtime"]);
    let writes = writer.into_inner();
    let attempted = Value::Array(
        expected_attempts
            .iter()
            .map(|a| a["Packet"].clone())
            .collect(),
    );
    compare(
        &writes.attempts,
        &attempted,
        &format!("C{op} attempted failure #{fail_at}"),
    );
    compare(
        &writes.frames,
        &case["Frames"],
        &format!("C{op} successful prefix #{fail_at}"),
    );
    let after = store.account_snapshot(&account.id).unwrap();
    invariant(
        &row(&case["PhysicalAfter"]),
        after
            .characters
            .iter()
            .find(|r| r.id == selected.id)
            .unwrap(),
        false,
    );
    assert_eq!(after.globals, case["AfterGlobals"]);
    assert_eq!(after.revision, case["AfterRevision"].as_i64().unwrap());
    assert_eq!(documents(sql), case["AfterDocuments"]);
    assert_eq!(
        case["BeforeDocuments"], case["AfterDocuments"],
        "source preview document no-write"
    );
    invariant(
        &row(&case["SiblingAfter"]),
        after
            .characters
            .iter()
            .find(|r| r.id != selected.id)
            .unwrap(),
        false,
    );
    if op == 42 && fail_at == 0 {
        assert!(
            writes
                .frames
                .iter()
                .any(|f| opcode(f) == 1361 && f.len() > 19),
            "original nonempty switch restored"
        );
    }
}
