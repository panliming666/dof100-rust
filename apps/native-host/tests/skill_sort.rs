#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    skill_edit::SkillEditScope,
    skill_sort,
    skill_training::{self, TrainingPublication},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn body(slots: &[(usize, u16)]) -> Vec<u8> {
    let mut result = vec![255; 28];
    for &(slot, skill) in slots {
        result[slot * 2..slot * 2 + 2].copy_from_slice(&skill.to_le_bytes());
    }
    result
}

#[test]
fn permutation_preserves_ranks_and_every_non_hotkey_slot() {
    let current = vec![(5, 3, 0), (46, 1, 1), (169, 9, 14), (174, 1, 102)];
    assert_eq!(
        skill_sort::sorted_hotkeys(&current, &body(&[(13, 5), (2, 46)])),
        Some(vec![(5, 3, 13), (46, 1, 2), (169, 9, 14), (174, 1, 102)])
    );
    assert_eq!(current[2..], [(169, 9, 14), (174, 1, 102)]);
}

#[test]
fn legacy_overlapping_slots_require_all_ids_and_keep_zero_ranks() {
    let current = vec![(5, 0, 0), (46, 2, 0), (169, 1, 1)];
    assert_eq!(
        skill_sort::sorted_hotkeys(&current, &body(&[(3, 5), (4, 46), (5, 169)])),
        Some(vec![(5, 0, 3), (46, 2, 4), (169, 1, 5)])
    );
    assert!(skill_sort::sorted_hotkeys(&current, &body(&[(0, 46), (1, 169)])).is_none());
}

#[test]
fn duplicate_unknown_missing_passive_and_wrong_lengths_are_rejected() {
    let current = vec![(5, 1, 0), (46, 1, 1), (174, 1, 102)];
    for request in [
        body(&[(0, 5), (1, 5)]),
        body(&[(0, 5), (1, 12)]),
        body(&[(0, 5)]),
        body(&[(0, 5), (1, 46), (2, 174)]),
        vec![255; 27],
        vec![255; 29],
    ] {
        assert!(skill_sort::sorted_hotkeys(&current, &request).is_none());
    }
}

#[test]
fn ffff_is_only_empty_and_large_ids_are_never_truncated() {
    assert!(skill_sort::sorted_hotkeys(&[(65535, 1, 0)], &body(&[])).is_none());
    assert!(skill_sort::sorted_hotkeys(&[(70000, 1, 0)], &body(&[(0, 4464)])).is_none());
    assert!(skill_sort::sorted_hotkeys(&[(5, 1, 14)], &body(&[])).is_none());
}

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn same(actual: CharacterRecord, mut expected: CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "{label}"
    );
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, expected, "all row headers {label}");
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let physical = row(&case["PhysicalBefore"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>physical.id,"owner"=>&physical.account_id,"slot"=>physical.slot,"name"=>&physical.name,"row"=>serde_json::to_string(&physical).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    for part in packet.chunks(3) {
        stream.write_all(part).unwrap();
    }
}
fn drain(stream: &mut TcpStream, sequence: &mut u16, selected: bool) -> Vec<Vec<u8>> {
    // A temporary quiet interval is not a command completion boundary: C4
    // can publish its ACK before later SQL and initial-appearance stages.
    // The real read-only C637 response follows all prior socket publications.
    request(stream, sequence, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..1000 {
        let packet = frame(stream).unwrap();
        if packet[0] == 1 && opcode(&packet) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                },
                "original C637 barrier response for the current session phase"
            );
            return frames;
        }
        frames.push(packet);
    }
    panic!("missing bounded C637 command barrier");
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn source_frames(actual: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "all frames {label}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual, &decode(expected), "complete source frame {label}");
    }
}

#[test]
#[ignore = "new CSharp dev C778, isolated MySQL and actual native TCP; GitHub Actions only"]
fn actual_csharp_skill_sort_sql_and_native_tcp() {
    let path = std::env::var("CSHARP_SKILL_SORT_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 31);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_SORT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_sort_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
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
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let mut saves = 0;
    let mut zero_writes = 0;
    for (index, case) in cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT skill_sort_case index={index}");
        let label = case["Name"].as_str().unwrap();
        seed(&mut sql, &account, case);
        let before = row(&case["PhysicalBefore"]);
        let mut selected =
            (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let mut roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        let mut snapshot = None;
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER skill_sort_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust skill sort rejected'").unwrap();
        }
        let result = skill_sort::execute_scoped(
            &store,
            SkillEditScope {
                row: selected.as_ref(),
                account: case["Owner"].as_str(),
                phase: case["Phase"].as_str().unwrap(),
                opcode: 778,
                body: &decode(&case["Body"]),
                now: case["Now"].as_i64().unwrap(),
                selected_snapshot: None,
            },
            case["CurrentOwner"].as_bool().unwrap(),
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER skill_sort_fault").unwrap();
        }
        let expected = case["Frames"].as_array().unwrap();
        let mut frames = Vec::new();
        result
            .publish(
                TrainingPublication {
                    store: &store,
                    selected: &mut selected,
                    owner_snapshot: &mut snapshot,
                    roster: &mut roster,
                    account: case["Owner"].as_str(),
                    now: case["Now"].as_i64().unwrap(),
                },
                |class, opcode, body| {
                    let original = decode(&expected[frames.len()]);
                    let sequence = u16::from_le_bytes(original[11..13].try_into().unwrap());
                    frames.push(
                        encode_native_server_packet(
                            MessageKey { class, opcode },
                            sequence,
                            body,
                            false,
                        )
                        .unwrap(),
                    );
                    Ok(())
                },
            )
            .unwrap();
        source_frames(&frames, &case["Frames"], label);
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap(),
            "actual SQL writes {label}"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterGlobals"],
            "full globals {label}"
        );
        let physical = store.characters(&account.id).unwrap().remove(0);
        same(physical.clone(), row(&case["PhysicalAfter"]), label);
        if case["BeforeRevision"] == case["AfterRevision"] {
            assert_eq!(physical, before, "raw rejected/noop row {label}");
            zero_writes += 1;
        } else {
            saves += 1;
        }
        if let Some(selected) = selected.as_ref() {
            same(selected.clone(), row(&case["SelectedAfter"]), label);
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
        let expected_roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterAfter"].clone()).unwrap();
        assert_eq!(roster.len(), expected_roster.len());
        for (actual, expected) in roster.iter().zip(expected_roster) {
            same(actual.clone(), expected, label);
        }
        if !case["Repeated"].is_null() {
            let result = skill_sort::execute_scoped(
                &store,
                SkillEditScope {
                    row: selected.as_ref(),
                    account: Some(&account.id),
                    phase: "Town",
                    opcode: 778,
                    body: &decode(&case["Body"]),
                    now: case["Now"].as_i64().unwrap(),
                    selected_snapshot: snapshot.as_ref(),
                },
                true,
            )
            .unwrap();
            assert!(result.edit.saved.is_none(), "repeat remains a raw no-op");
            let mut repeated = Vec::new();
            result
                .publish(
                    TrainingPublication {
                        store: &store,
                        selected: &mut selected,
                        owner_snapshot: &mut snapshot,
                        roster: &mut roster,
                        account: Some(&account.id),
                        now: case["Now"].as_i64().unwrap(),
                    },
                    |class, opcode, body| {
                        let original = decode(&case["Repeated"]["Frames"][repeated.len()]);
                        let sequence = u16::from_le_bytes(original[11..13].try_into().unwrap());
                        repeated.push(
                            encode_native_server_packet(
                                MessageKey { class, opcode },
                                sequence,
                                body,
                                false,
                            )
                            .unwrap(),
                        );
                        Ok(())
                    },
                )
                .unwrap();
            source_frames(
                &repeated,
                &case["Repeated"]["Frames"],
                "actual repeated command",
            );
            assert_eq!(
                store.world_revision().unwrap(),
                case["Repeated"]["AfterRevision"].as_i64().unwrap()
            );
            assert_eq!(
                store.characters(&account.id).unwrap()[0],
                physical,
                "repeat raw durable state"
            );
        }
        if !case["Followup"].is_null() {
            let followup = &case["Followup"];
            assert_eq!(followup["Opcode"], 483);
            assert_eq!(
                store.world_revision().unwrap(),
                followup["BeforeRevision"].as_i64().unwrap()
            );
            let result = skill_training::execute_reset(
                &store,
                selected.as_ref(),
                Some(&account.id),
                "Town",
                &decode(&followup["Body"]),
                case["Now"].as_i64().unwrap(),
            )
            .unwrap();
            assert!(result.saved.is_some(), "source reset retains its own save");
            let mut frames = Vec::new();
            result
                .publish_reset(
                    &store,
                    &mut selected,
                    &mut snapshot,
                    &mut roster,
                    case["Now"].as_i64().unwrap(),
                    |class, opcode, body| {
                        let original = decode(&followup["Frames"][frames.len()]);
                        let sequence = u16::from_le_bytes(original[11..13].try_into().unwrap());
                        frames.push(
                            encode_native_server_packet(
                                MessageKey { class, opcode },
                                sequence,
                                body,
                                false,
                            )
                            .unwrap(),
                        );
                        Ok(())
                    },
                )
                .unwrap();
            source_frames(&frames, &followup["Frames"], "sort-repeat-reset chain");
            assert_eq!(
                store.world_revision().unwrap(),
                followup["AfterRevision"].as_i64().unwrap()
            );
            assert_eq!(store.world_globals().unwrap(), followup["AfterGlobals"]);
            same(
                store.characters(&account.id).unwrap().remove(0),
                row(&followup["PhysicalAfter"]),
                "sort-repeat-reset physical row",
            );
            same(
                selected.clone().unwrap(),
                row(&followup["SelectedAfter"]),
                "sort-repeat-reset selected row",
            );
            let expected_roster: Vec<CharacterRecord> =
                serde_json::from_value(followup["RosterAfter"].clone()).unwrap();
            assert_eq!(roster.len(), expected_roster.len());
            for (actual, expected) in roster.iter().zip(expected_roster) {
                same(actual.clone(), expected, "sort-repeat-reset roster");
            }
        }
    }
    assert!(saves >= 8 && zero_writes >= 15);
    println!("FIXTURE_CHECKPOINT skill_sort_tcp index=0");
    // Actual listener route, authenticated request, no-selection rejection,
    // successful edit, exact repeat, failed SQL, and C7/reselect persistence.
    let initial = &cases[0];
    seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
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
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut sequence = 0;
    request(
        &mut stream,
        &mut sequence,
        585,
        &[&[0u8; 8][..], b"aabbccddee77"].concat(),
    );
    request(&mut stream, &mut sequence, 8, &[]);
    assert!(
        drain(&mut stream, &mut sequence, false)
            .iter()
            .any(|frame| frame[0] == 0 && opcode(frame) == 2)
    );
    request(&mut stream, &mut sequence, 778, &decode(&initial["Body"]));
    let frames = drain(&mut stream, &mut sequence, false);
    assert_eq!(frames.len(), 1);
    assert_eq!(
        (frames[0][0], opcode(&frames[0]), &frames[0][16..]),
        (1, 778, &[0, 20, 0][..])
    );
    request(&mut stream, &mut sequence, 4, &[0, 0]);
    assert!(
        drain(&mut stream, &mut sequence, true)
            .iter()
            .any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1)
    );
    for attempt in 0..2 {
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 778, &decode(&initial["Body"]));
        let frames = drain(&mut stream, &mut sequence, true);
        assert_eq!(frames.len(), 2);
        for (actual, expected) in frames.iter().zip(initial["Frames"].as_array().unwrap()) {
            let expected = decode(expected);
            assert_eq!(&actual[..3], &expected[..3]);
            assert_eq!(&actual[16..], &expected[16..]);
        }
        if store.characters(&account.id).unwrap()[0].state().unwrap()["skills"]
            == row(&initial["PhysicalAfter"]).state().unwrap()["skills"]
        {
            assert_eq!(
                store.world_revision().unwrap(),
                revision + i64::from(attempt == 0),
                "only the first actual TCP permutation commits"
            );
        } else {
            panic!("actual TCP did not save the sorted source layout");
        }
    }
    let saved = store.characters(&account.id).unwrap().remove(0);
    let revision = store.world_revision().unwrap();
    sql.query_drop("CREATE TRIGGER skill_sort_tcp_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic TCP skill sort rejected'").unwrap();
    request(
        &mut stream,
        &mut sequence,
        778,
        &body(&[(0, 5), (1, 46), (2, 169), (6, 190)]),
    );
    let frames = drain(&mut stream, &mut sequence, true);
    sql.query_drop("DROP TRIGGER skill_sort_tcp_fault").unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(&frames[0][16..], &[0, 20, 0]);
    assert_eq!((frames[1][0], opcode(&frames[1])), (0, 19));
    assert_eq!(store.world_revision().unwrap(), revision);
    assert_eq!(store.characters(&account.id).unwrap()[0], saved);
    println!("FIXTURE_CHECKPOINT skill_sort_tcp index=1");
    // C483 uses the same socket's cached roster authority. It must accept the
    // successful C778 row after both the raw no-op and rejected save above.
    let followup = &initial["Followup"];
    assert_eq!(followup["Opcode"], 483);
    let revision = store.world_revision().unwrap();
    request(&mut stream, &mut sequence, 483, &decode(&followup["Body"]));
    let frames = drain(&mut stream, &mut sequence, true);
    let expected = followup["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), expected.len());
    assert_eq!(frames.len(), 2);
    assert_eq!((frames[0][0], opcode(&frames[0])), (0, 19));
    assert_eq!((frames[1][0], opcode(&frames[1])), (1, 483));
    for (actual, expected) in frames.iter().zip(expected) {
        let expected = decode(expected);
        let sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
        let expected = encode_native_server_packet(
            MessageKey {
                class: expected[0],
                opcode: opcode(&expected),
            },
            sequence,
            &expected[16..],
            false,
        )
        .unwrap();
        assert_eq!(
            actual, &expected,
            "original reset frame on the same TCP session"
        );
    }
    let reset_writes =
        followup["AfterRevision"].as_i64().unwrap() - followup["BeforeRevision"].as_i64().unwrap();
    assert_eq!(
        store.world_revision().unwrap(),
        revision + reset_writes,
        "C483 retains the source independent save after sorting"
    );
    let reset = store.characters(&account.id).unwrap().remove(0);
    let expected_reset = row(&followup["PhysicalAfter"]);
    for field in ["skills", "sp_spent"] {
        assert_eq!(
            reset.state().unwrap()[field],
            expected_reset.state().unwrap()[field],
            "source reset field {field} after the actual TCP chain"
        );
    }
    request(&mut stream, &mut sequence, 7, &[]);
    assert!(
        drain(&mut stream, &mut sequence, false)
            .iter()
            .any(|frame| frame[0] == 1 && opcode(frame) == 7)
    );
    request(&mut stream, &mut sequence, 4, &[0, 0]);
    let reentry = drain(&mut stream, &mut sequence, true);
    let panel = reentry
        .iter()
        .find(|frame| frame[0] == 0 && opcode(frame) == 19)
        .unwrap();
    assert_eq!(&panel[16..], &decode(&followup["Frames"][0])[16..]);
    assert_eq!(
        store.characters(&account.id).unwrap()[0].state().unwrap()["skills"],
        reset.state().unwrap()["skills"]
    );
    assert_eq!(
        reset.state().unwrap()["skills"],
        saved.state().unwrap()["skills"],
        "reset preserves the source sorted hotkey slots"
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SKILL_SORT_SOURCE_PASS cases=31 saves={saves} raw-zero-writes={zero_writes} opcode=778 tcp=success,repeat,reject,sql-failure,reset483,c7-reselect source=c1a8d2"
    );
}
