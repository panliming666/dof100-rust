use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::AdventureSession,
    daily_fatigue::normalize_fatigue,
    entry_selection::ordinary_selection_bodies,
    mailbox::prepare_mail,
    selection_packets::{self, SelectionPacketContext, SelectionPacketView},
    store::{CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::io::Read;
#[path = "support/appearance.rs"]
mod appearance;

pub(crate) fn compare(mut actual: Vec<u8>, expected: &[u8], label: &str) {
    assert_eq!(&actual[..3], &expected[..3], "frame type {label}");
    let opcode = u16::from_le_bytes(actual[1..3].try_into().unwrap());
    if actual[15] == 1 {
        assert_eq!(
            &actual[7..16],
            &expected[7..16],
            "compressed header {label}"
        );
        let mut a = Vec::new();
        let mut e = Vec::new();
        flate2::read::ZlibDecoder::new(&actual[16..])
            .read_to_end(&mut a)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut e)
            .unwrap();
        assert_eq!(a, e, "complete decompressed body {label}");
        return;
    }
    assert_eq!(actual.len(), expected.len(), "frame length {label}");
    assert_eq!(
        dof100_wire::checksum(&actual[11..]),
        u32::from_le_bytes(actual[7..11].try_into().unwrap()),
        "actual checksum {label}"
    );
    assert_eq!(
        dof100_wire::checksum(&expected[11..]),
        u32::from_le_bytes(expected[7..11].try_into().unwrap()),
        "source checksum {label}"
    );
    if actual[0] == 0 && opcode == 1 {
        let time = |frame: &[u8]| {
            frame[29..34].iter().enumerate().fold(0u64, |n, (i, b)| {
                n | (u64::from((b.rotate_right(2) ^ 0xb5) & 127) << (i * 7))
            })
        };
        assert!(
            time(&actual).abs_diff(time(expected)) <= 3,
            "native clock {label}"
        );
        actual[29..34].copy_from_slice(&expected[29..34]);
    }
    if actual[0] == 0 && matches!(opcode, 2 | 13) && actual.get(16) == Some(&1) {
        appearance::normalize(&mut actual[16..], &expected[16..], opcode == 2);
    }
    if actual[0] == 0 && matches!(opcode, 1755 | 66) {
        let offsets = if opcode == 1755 {
            assert_eq!(actual[16], expected[16]);
            assert_eq!(actual.len(), 17 + usize::from(actual[16]) * 9);
            (0..usize::from(actual[16]))
                .map(|i| 18 + i * 9)
                .collect::<Vec<_>>()
        } else {
            assert_eq!(actual.len(), 27);
            assert_eq!(&actual[16..19], &expected[16..19]);
            vec![19]
        };
        for at in offsets {
            let a = u64::from_le_bytes(actual[at..at + 8].try_into().unwrap());
            let e = u64::from_le_bytes(expected[at..at + 8].try_into().unwrap());
            if e == u64::from(u32::MAX) {
                assert_eq!(a, e, "solo sentinel {label}");
            } else {
                assert!(a.abs_diff(e) <= 3, "contract TTL {label}");
            }
            actual[at..at + 8].copy_from_slice(&expected[at..at + 8]);
        }
    }
    let checksum = dof100_wire::checksum(&actual[11..]);
    actual[7..11].copy_from_slice(&checksum.to_le_bytes());
    assert_eq!(actual, expected, "all frame bytes {label}");
}
fn capture(
    case: &Value,
    key: &str,
) -> (
    NativeAccountSnapshot,
    CharacterRecord,
    SelectionPacketContext,
) {
    let input = &case["Captures"][key];
    let row = serde_json::from_value(input["Row"].clone()).unwrap();
    let snapshot = NativeAccountSnapshot {
        revision: 0,
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        globals: input["Globals"].clone(),
        characters: serde_json::from_value(input["Characters"].clone()).unwrap(),
    };
    let context = SelectionPacketContext {
        now: input["Now"].as_i64().unwrap(),
        legacy_room: true,
        account_options_due: case["InputOptionsDue"].as_bool().unwrap_or(true),
    };
    (snapshot, row, context)
}
#[test]
#[ignore = "actual C# sixteen full C4 streams and live publication-boundary snapshots; GitHub Actions only"]
fn actual_csharp_selection_packets_all_frames_from_original_stage_rows() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionPackets"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let mut frames_count = 0;
    let mut reset_count = 0;
    let mut sync_changes = 0;
    for case in cases {
        assert!(case["Error"].is_null(), "source full C4 {}", case["Name"]);
        let (packets, reset, changed) = publications(case);
        reset_count += usize::from(reset);
        sync_changes += changed;
        frames_count += compare_stream(case, &packets);
        if let Some(field) = match case["Variant"].as_u64() {
            Some(14) => Some("completed_quests"),
            Some(15) => Some("story_books"),
            _ => None,
        } {
            let select_state = capture(case, "Select").1.state().unwrap();
            let area_state = capture(case, "Area").1.state().unwrap();
            let after_state = capture(case, "AfterMail").1.state().unwrap();
            assert_ne!(
                select_state[field], area_state[field],
                "source late account sync {field} {}",
                case["Name"]
            );
            assert_eq!(
                area_state[field], after_state[field],
                "source late account sync retained after mail {field} {}",
                case["Name"]
            );
        }
    }
    assert!(reset_count >= 3);
    assert!(sync_changes >= 2);
    println!(
        "NATIVE_SELECTION_PACKETS_CSHARP_PASS cases={} frames={} daily-resets={} later-quest-sync={} source-snapshots=seven-boundaries compression=full-content wire=exact",
        cases.len(),
        frames_count,
        reset_count,
        sync_changes
    );
}

pub(crate) fn old_adventure(case: &Value) -> Option<AdventureSession> {
    let input = &case["InputAdventure"];
    (!input.is_null()).then(|| AdventureSession {
        challenge_award_pending: false,
        last_challenge_state: String::new(),
        owner: u16::try_from(input["Owner"].as_u64().unwrap()).unwrap(),
        day: i32::try_from(input["Day"].as_i64().unwrap()).unwrap(),
        progress: serde_json::from_value(input["Progress"].clone()).unwrap(),
        challenges: input["Challenge1763"]
            .as_str()
            .map(|encoded| STANDARD.decode(encoded).unwrap())
            .unwrap_or_default(),
        mastery_level: u32::try_from(input["MasteryLevel"].as_u64().unwrap()).unwrap(),
        last_mastery_experience: input["LastExperience"].as_u64().unwrap(),
    })
}
fn publications(case: &Value) -> (Vec<EntryPacket>, bool, usize) {
    let mut reset = false;
    let guild_roster: Vec<CharacterRecord> =
        serde_json::from_value(case["AllCharacters"].clone()).unwrap();
    let (ack_snapshot, ack, ack_context) = capture(case, "Ack");
    let (select_snapshot, select, select_context) = capture(case, "Select");
    let (pre_snapshot, pre, pre_context) = capture(case, "Prelude");
    let (area_snapshot, area, area_context) = capture(case, "Area");
    let (adventure_snapshot, adventure, adventure_context) = capture(case, "Adventure");
    let (details_snapshot, details, details_context) = capture(case, "Details");
    let (after_snapshot, after, after_context) = capture(case, "AfterMail");
    let stored_document = case["DocumentsBefore"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .map(|d| &d["Payload"]);
    let document = if case["InputAuctionCache"].is_null() {
        stored_document
    } else {
        Some(&case["InputAuctionCache"])
    };
    let mut mail = prepare_mail(document, &details, details_context.now).unwrap();
    if case["RejectHighestDocument"] == true {
        mail.notifications.created = false;
    }
    let mut packets = selection_packets::select_ack(&ack, ack_context).unwrap();
    let state = ack.state().unwrap();
    if normalize_fatigue(&state, select_context.now).unwrap() != state
        && normalize_fatigue(&select.state().unwrap(), select_context.now).unwrap()
            == select.state().unwrap()
    {
        packets.push(EntryPacket {
            class: 0,
            opcode: 36,
            body: ordinary_selection_bodies(&select, select_context.now, true)
                .unwrap()
                .fatigue36
                .to_vec(),
            compressed: false,
        });
        reset = true;
    }
    packets.extend(
        selection_packets::select_burst(
            SelectionPacketView {
                snapshot: &select_snapshot,
                row: &select,
                guild_roster: &guild_roster,
            },
            select_context,
            &mail.notifications,
        )
        .unwrap(),
    );
    packets.extend(selection_packets::town_prelude(&pre).unwrap());
    packets.extend(
        selection_packets::town_area(
            SelectionPacketView {
                snapshot: &area_snapshot,
                row: &area,
                guild_roster: &guild_roster,
            },
            area_context,
        )
        .unwrap(),
    );
    packets.extend(
        selection_packets::adventure_login_cached(
            SelectionPacketView {
                snapshot: &adventure_snapshot,
                row: &adventure,
                guild_roster: &guild_roster,
            },
            adventure_context,
            old_adventure(case).as_ref(),
        )
        .unwrap(),
    );
    packets.extend(
        selection_packets::town_details(
            SelectionPacketView {
                snapshot: &details_snapshot,
                row: &details,
                guild_roster: &guild_roster,
            },
            details_context,
        )
        .unwrap(),
    );
    packets.extend(
        selection_packets::after_mail(
            SelectionPacketView {
                snapshot: &after_snapshot,
                row: &after,
                guild_roster: &guild_roster,
            },
            after_context,
            &mail.notifications,
        )
        .unwrap(),
    );
    let select_state = select.state().unwrap();
    let area_state = area.state().unwrap();
    // Source SyncAccountQuests shares both completed quests and unlocked story
    // books. Variant 14 exercises the former; variant 15 exercises only the latter.
    let changed = usize::from(
        ["completed_quests", "story_books"]
            .iter()
            .any(|field| select_state[*field] != area_state[*field]),
    );
    assert_eq!(ack_snapshot.account.id, after_snapshot.account.id);
    assert_eq!(pre_snapshot.account.id, after_snapshot.account.id);
    assert!(pre_context.now <= after_context.now);

    (packets, reset, changed)
}
fn compare_stream(case: &Value, packets: &[EntryPacket]) -> usize {
    let expected = case["Frames"].as_array().unwrap();
    assert_eq!(
        packets.len(),
        expected.len(),
        "complete C4 frame count {}",
        case["Name"]
    );
    let mut sequence = case
        .get("InputSequence")
        .map_or(0, |value| u16::try_from(value.as_u64().unwrap()).unwrap());
    let mut encoded = Vec::new();
    for p in packets {
        let packet_sequence = if p.compressed {
            0
        } else {
            let current = sequence;
            sequence = sequence.wrapping_add(1);
            current
        };
        encoded.extend(
            dof100_wire::encode_native_server_packet(
                dof100_wire::MessageKey {
                    class: p.class,
                    opcode: p.opcode,
                },
                packet_sequence,
                &p.body,
                p.compressed,
            )
            .unwrap(),
        );
    }
    let mut cursor = std::io::Cursor::new(encoded);
    for (i, frame) in expected.iter().enumerate() {
        let mut header = [0; 16];
        cursor.read_exact(&mut header).unwrap();
        let len = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut actual = vec![0; len];
        actual[..16].copy_from_slice(&header);
        cursor.read_exact(&mut actual[16..]).unwrap();
        compare(
            actual,
            &STANDARD.decode(frame.as_str().unwrap()).unwrap(),
            &format!("{} frame{i}", case["Name"]),
        );
    }
    assert_eq!(cursor.position() as usize, cursor.get_ref().len());

    expected.len()
}

#[test]
#[ignore = "actual C# SQL-rejected C4 saves, original null policies and partial/full publications; GitHub Actions only"]
fn actual_csharp_selection_failed_saves_preserve_source_ack_and_continue_boundaries() {
    use dof100_native_host::selection_switch::{SelectionSaveFailure, SelectionStage, plan_stage};
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionFailures"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 11);
    let baseline = source["Game"]["SelectionMutations"]["Stages"]
        .as_array()
        .unwrap();
    let mut continued = 0;
    let mut aborted = 0;
    let mut frames = 0;
    for target in cases {
        let name = target["Stage"].as_str().unwrap();
        let case = &target["Case"];
        assert_eq!(case["FaultInjected"], true);
        let original = baseline
            .iter()
            .find(|b| b["Variant"] == target["Variant"])
            .unwrap();
        let phase = original["Phases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Name"] == if name == "MailDocument" { "Mail" } else { name })
            .unwrap();
        assert_eq!(
            phase["SqlCommits"], 1,
            "baseline must prove attempted original save {name}"
        );
        if name == "MailDocument" {
            assert_eq!(case["RejectHighestDocument"], true);
            assert_eq!(case["FreshHighest"], true);
            assert!(case["Error"].is_null());
            let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
            let after: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
            assert_ne!(
                after.state().unwrap()["level100_highest_mail_sent"],
                true,
                "document rejection must stop the independent marker"
            );
            assert_eq!(
                case["DocumentsBefore"], case["DocumentsAfter"],
                "rejected document preserves all payloads"
            );
            assert_eq!(
                input.state().unwrap()["skill_switch_cn"],
                after.state().unwrap()["skill_switch_cn"],
                "no marker prune after a rejected document"
            );
            let (packets, _, _) = publications(case);
            frames += compare_stream(case, &packets);
            continued += 1;
            continue;
        }
        let before: CharacterRecord = serde_json::from_value(phase["Before"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: phase["RevisionBefore"].as_i64().unwrap(),
            account: serde_json::from_value(original["Account"].clone()).unwrap(),
            globals: phase["GlobalsBefore"].clone(),
            characters: serde_json::from_value(phase["PhysicalRosterBefore"].clone()).unwrap(),
        };
        let (stage, policy) = match name {
            "Starter" => (
                SelectionStage::Starter,
                SelectionSaveFailure::ReloadAndKeepSelected,
            ),
            "Level" => (SelectionStage::LevelDirect, SelectionSaveFailure::Propagate),
            "Growth" => (SelectionStage::Growth, SelectionSaveFailure::KeepSelected),
            "Guide" => (SelectionStage::Guide, SelectionSaveFailure::KeepSelected),
            "AcceptedAppend" => (
                SelectionStage::AcceptedAppend,
                SelectionSaveFailure::RestoreAcceptedAndContinue,
            ),
            "AcceptedRetain" => (
                SelectionStage::AcceptedRetain,
                SelectionSaveFailure::AbortIo,
            ),
            "Hunt:3458" => (
                SelectionStage::Hunt(3458),
                SelectionSaveFailure::StopHuntAndContinue,
            ),
            "Avatar" => (SelectionStage::Avatar, SelectionSaveFailure::KeepSelected),
            "DailyFatigue" => (
                SelectionStage::DailyFatigue,
                SelectionSaveFailure::KeepSelected,
            ),
            "Mail" => (
                SelectionStage::MailMarker,
                SelectionSaveFailure::ReloadAndKeepSelected,
            ),
            _ => panic!("actual failure stage {name}"),
        };
        let candidate =
            plan_stage(&snapshot, &before, stage, original["Now"].as_i64().unwrap()).unwrap();
        assert!(candidate.attempted);
        assert_eq!(candidate.failure, policy);
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let after: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        let old = input.state().unwrap();
        let next = after.state().unwrap();
        if matches!(
            stage,
            SelectionStage::LevelDirect | SelectionStage::AcceptedRetain
        ) {
            assert_eq!(
                case["Error"],
                if stage == SelectionStage::LevelDirect {
                    "MySqlException"
                } else {
                    "IOException"
                }
            );
            assert!(
                case["Frames"].as_array().unwrap().is_empty(),
                "abort precedes ACK {name}"
            );
            assert!(case["Captures"].as_object().unwrap().is_empty());
            if stage == SelectionStage::LevelDirect {
                assert_eq!(after.level, input.level);
            } else {
                assert_eq!(
                    next["accepted_quests"],
                    before.state().unwrap()["accepted_quests"]
                );
            }
            aborted += 1;
            continue;
        }
        assert!(
            case["Error"].is_null(),
            "source continuation {name}: {}",
            case["Error"]
        );
        match stage {
            SelectionStage::Starter => assert!(next.get("equipment").is_none()),
            SelectionStage::Growth => assert_eq!(next["skills"], old["skills"]),
            SelectionStage::Guide => assert_ne!(next["quest_reward_receipts"]["6404"], true),
            SelectionStage::AcceptedAppend => {
                let snapshot = NativeAccountSnapshot {
                    revision: 0,
                    account: serde_json::from_value(case["Account"].clone()).unwrap(),
                    globals: case["InputGlobals"].clone(),
                    characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
                };
                let retained = plan_stage(
                    &snapshot,
                    &input,
                    SelectionStage::AcceptedRetain,
                    case["BeforeMillis"].as_i64().unwrap() / 1000,
                )
                .unwrap();
                let (_, selected, _) = capture(case, "Select");
                assert_eq!(
                    selected.state().unwrap()["accepted_quests"],
                    retained.next.state().unwrap()["accepted_quests"],
                    "failed append restores source accepted before its independent retention"
                );
            }
            SelectionStage::Hunt(_) => assert!(
                !next["completed_quests"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|q| q == 3472)
            ),
            SelectionStage::Avatar => assert_eq!(next["avatar_inventory"], old["avatar_inventory"]),
            SelectionStage::DailyFatigue => assert_eq!(next["fatigue_day"], "20000101"),
            SelectionStage::MailMarker => {
                assert_ne!(next["level100_highest_mail_sent"], true);
                assert_eq!(case["FreshHighest"], true);
                assert_ne!(
                    case["DocumentsBefore"], case["DocumentsAfter"],
                    "this must create a real letter before rejecting its separate marker"
                );
                assert!(case["DocumentsAfter"].as_array().unwrap().iter().any(|d| {
                    d["Key"] == "auction-mailbox"
                        && d["Payload"]["Level100Deliveries"]
                            .as_array()
                            .is_some_and(|v| !v.is_empty())
                }));
            }
            _ => unreachable!(),
        }
        let (packets, reset, _) = publications(case);
        if stage == SelectionStage::DailyFatigue {
            assert!(!reset, "failed save emits no daily reset notification");
        }
        frames += compare_stream(case, &packets);
        continued += 1;
    }
    assert_eq!(aborted, 2);
    assert_eq!(continued, 9);
    println!(
        "NATIVE_SELECTION_FAILURES_CSHARP_PASS cases={} aborted-before-ack={} continued={} full-frames={} SQL=rejected policies=actual daily-lazy-getter=preserved mail=document-before-marker",
        cases.len(),
        aborted,
        continued,
        frames
    );
}

#[test]
#[ignore = "actual C# C4 positive pools, raw runtime roles, sibling and foreign physical serialization; GitHub Actions only"]
fn actual_csharp_selection_packets_fixed_pool_runtime_and_foreign_serialization() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["SelectionPackets"]["FixedCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 4);
    let mut frames = 0;
    for case in cases {
        assert!(
            case["Error"].is_null(),
            "actual positive C4 {}",
            case["FixedVariant"]
        );
        for key in ["Ack", "Select", "Area", "AfterMail"] {
            let (snapshot, physical, _) = capture(case, key);
            let actual =
                dof100_native_host::selection_switch::source_selected_runtime(&snapshot, &physical)
                    .unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["Captures"][key]["Selected"].clone()).unwrap();
            assert_eq!(
                actual.state().unwrap(),
                expected.state().unwrap(),
                "source runtime at {key}"
            );
            let mut metadata = expected.clone();
            metadata.state_json = actual.state_json.clone();
            assert_eq!(actual, metadata);
            assert!(
                actual.state().unwrap()["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i[0] == 363 && i[1] == 3033 && i[2] == 3)
            );
            assert!(
                !physical
                    .state()
                    .unwrap()
                    .get("inventory")
                    .and_then(Value::as_array)
                    .is_some_and(|v| v.iter().any(|i| i[0] == 363))
            );
        }
        let all = case["AllCharacters"].as_array().unwrap();
        let after = case["AfterCharacters"].as_array().unwrap();
        assert_eq!(all.len(), 3);
        assert_eq!(after.len(), 3);
        let selected: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        for role in after {
            let role: CharacterRecord = serde_json::from_value(role.clone()).unwrap();
            assert_eq!(role.state().unwrap()["inventory"], serde_json::json!([]));
            if role.id != selected.id {
                let before: CharacterRecord = serde_json::from_value(
                    all.iter()
                        .find(|v| v["Id"].as_u64() == Some(u64::from(role.id)))
                        .unwrap()
                        .clone(),
                )
                .unwrap();
                assert_eq!(
                    role.state().unwrap()["skill_switch_cn"],
                    before.state().unwrap()["skill_switch_cn"],
                    "unselected/foreign references are never pruned"
                );
            }
        }
        let (packets, reset, _) = publications(case);
        assert!(reset);
        frames += compare_stream(case, &packets);
    }
    println!(
        "NATIVE_SELECTION_FIXED_PACKETS_CSHARP_PASS cases={} frames={} pool=own3,foreign5 selected=raw-runtime physical=independent peers=unpruned escaped-key=positive-canonical",
        cases.len(),
        frames
    );
}

#[test]
#[ignore = "actual C# shared auction cache differs from SQL at the same revision before C4; GitHub Actions only"]
fn actual_csharp_selection_packets_preserve_newer_shared_auction_cache() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual pinned C# source");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["SelectionPackets"]["CachedCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 1);
    let mut frames = 0;
    for case in cases {
        assert!(case["Error"].is_null());
        let old = case["DocumentsBefore"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap();
        let after = case["DocumentsAfter"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap();
        assert_ne!(case["InputAuctionCache"], old["Payload"]);
        assert_eq!(
            case["InputAuctionCache"]["NextId"].as_u64().unwrap(),
            old["Payload"]["NextId"].as_u64().unwrap_or(1) + 100
        );
        assert_eq!(
            after["Revision"].as_i64().unwrap(),
            old["Revision"].as_i64().unwrap() + 1
        );
        assert_eq!(
            after["Payload"]["NextId"].as_u64().unwrap(),
            case["InputAuctionCache"]["NextId"].as_u64().unwrap() + 1,
            "C4 saves from actual cached NextId, not SQL's older payload"
        );
        let (packets, _, _) = publications(case);
        frames += compare_stream(case, &packets);
    }
    println!(
        "NATIVE_SELECTION_CACHED_PACKETS_CSHARP_PASS cases={} frames={} shared-cache=same-revision-newer-payload SQL-reload=none highest-doc=actual-CAS",
        cases.len(),
        frames
    );
}

#[test]
#[ignore = "actual repeated C4 preserves same-owner HUD and independently commits Unregister town rest; GitHub Actions only"]
fn actual_csharp_selection_warm_c4_hud_and_unregistration_boundaries() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let family = &source["Game"]["SelectionWarm"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(family["OtherCases"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 5);
    let mut frames = 0;
    for case in cases.iter().copied() {
        assert!(
            case["Error"].is_null(),
            "actual repeated C4 {}",
            case["Name"]
        );
        assert_eq!(case["InputOptionsDue"], false);
        let old = old_adventure(case).unwrap();
        let variant = case["Variant"].as_u64().unwrap();
        assert_eq!(
            u64::from(old.owner),
            case["InputSelected"]["Id"].as_u64().unwrap()
        );
        assert_eq!(
            u64::from(old.owner) == case["Input"]["Id"].as_u64().unwrap(),
            variant < 3
        );
        assert!(
            !old.challenges.is_empty(),
            "first actual C4 warmed challenge cache"
        );
        let (packets, reset, _) = publications(case);
        assert!(
            !reset,
            "repeat current-day C4 has no daily reset publication"
        );
        assert!(
            !packets.iter().any(|p| p.class == 0 && p.opcode == 173),
            "same account retains initialized options"
        );
        assert_eq!(
            packets.iter().any(|p| p.class == 0 && p.opcode == 1763),
            variant >= 3,
            "changed selected identity resets challenge HUD"
        );
        let mut core = case.clone();
        core["Frames"] = case["CoreFrames"].clone();
        let sequence = u16::try_from(case["InputSequence"].as_u64().unwrap()).unwrap();
        let first = STANDARD
            .decode(case["CoreFrames"][0].as_str().unwrap())
            .unwrap();
        assert_eq!(
            u16::from_le_bytes(first[11..13].try_into().unwrap()),
            sequence,
            "warm source retains the pre-command connection sequence"
        );
        frames += compare_stream(&core, &packets);
        if matches!(variant, 1 | 3) {
            let saves = case["WorldSaves"].as_array().unwrap();
            assert!(
                !saves.is_empty(),
                "actual Unregister saved elapsed online rest"
            );
            let before: CharacterRecord =
                serde_json::from_value(case["InputSelected"].clone()).unwrap();
            let first: CharacterRecord = serde_json::from_value(saves[0]["Row"].clone()).unwrap();
            assert_eq!(before.state().unwrap()["town_rest_seconds"], 600);
            let remaining = first.state().unwrap()["town_rest_seconds"]
                .as_i64()
                .unwrap();
            assert!(
                (580..=588).contains(&remaining),
                "trusted injected 12 seconds plus actual dispatch time"
            );
            assert!(
                case["Captures"]["Ack"]["Revision"].as_i64().unwrap()
                    >= saves[0]["Revision"].as_i64().unwrap(),
                "Unregister save precedes ACK and migration CAS"
            );
            assert_eq!(
                case["PostFrames"].as_array().unwrap().iter().any(|f| {
                    let bytes = STANDARD.decode(f.as_str().unwrap()).unwrap();
                    bytes[0] == 0 && u16::from_le_bytes(bytes[1..3].try_into().unwrap()) == 4
                }),
                variant == 1,
                "Dispatch's common rest update follows C4 core"
            );
        }
        if variant == 4 {
            let old_id = case["InputSelected"]["Id"].as_u64().unwrap();
            let old: CharacterRecord = serde_json::from_value(
                case["AfterCharacters"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["Id"].as_u64() == Some(old_id))
                    .unwrap()
                    .clone(),
            )
            .unwrap();
            assert_eq!(
                old.state().unwrap()["town_rest_seconds"],
                600,
                "failed old-role save preserves physical rest and the new selection continues"
            );
            assert!(case["WorldSaves"].as_array().unwrap().iter().all(|v| {
                serde_json::from_value::<CharacterRecord>(v["Row"].clone())
                    .unwrap()
                    .state()
                    .unwrap()["town_rest_seconds"]
                    == 600
            }));
        }
        if variant == 2 {
            assert!(
                packets.iter().any(|p| p.class == 0 && p.opcode == 1878),
                "older HUD level forces exact source skill refresh"
            );
        }
        assert_eq!(case["EntryQuestSyncPending"], true);
    }
    println!(
        "NATIVE_SELECTION_WARM_PACKETS_CSHARP_PASS cases={} frames={frames} HUD=same-owner Unregister=SQL-before-ACK rest=monotonic core+post=separate",
        cases.len()
    );
}

#[test]
#[ignore = "actual stale session roster at C4's Unregister then original Starter cache refresh; GitHub Actions only"]
fn actual_csharp_selection_stale_roster_refreshes_only_after_unregistration() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["SelectionWarm"]["StaleCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 2);
    let mut frames = 0;
    for case in cases {
        assert!(case["Error"].is_null());
        assert_eq!(
            case["FaultInjected"], false,
            "real stale-row comparison, no SQL rejection trigger"
        );
        let old: CharacterRecord = serde_json::from_value(case["InputSelected"].clone()).unwrap();
        let physical: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        assert_eq!(old.id, physical.id);
        if case["Variant"] == 5 {
            assert_eq!(
                old.state().unwrap()["gold"].as_i64().unwrap() + 1,
                physical.state().unwrap()["gold"].as_i64().unwrap()
            );
        } else {
            assert_eq!(case["Variant"], 6);
            assert_eq!(
                old, physical,
                "public role metadata and literal JSON can match while source's hidden fixed token is stale"
            );
            assert_ne!(
                case["InputRequestedFixedRevision"],
                case["InputCurrentFixedRevision"]
            );
        }
        let roster = case["InputSessionRoster"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["Id"].as_u64() == Some(u64::from(old.id)))
            .unwrap();
        assert_eq!(
            serde_json::from_value::<CharacterRecord>(roster.clone()).unwrap(),
            old,
            "requested cached roster stays stale until source chooses it"
        );
        let snapshot = NativeAccountSnapshot {
            revision: case["InputRevision"].as_i64().unwrap(),
            account: serde_json::from_value(case["Account"].clone()).unwrap(),
            characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
            globals: case["InputGlobals"].clone(),
        };
        assert_eq!(
            dof100_native_host::selection_session::validate_requested_roster(&snapshot, &old),
            Err(dof100_native_host::store::StoreError::RevisionConflict),
            "staged admission must preserve the older initial Unregister CAS"
        );
        let current =
            dof100_native_host::selection_switch::source_selected_runtime(&snapshot, &physical)
                .unwrap();
        let pool = &snapshot.globals["AccountFixedMaterials"][snapshot.account.id.as_str()];
        if !pool.is_null() && pool["Revision"] != 0 {
            assert_eq!(
                dof100_native_host::selection_session::validate_requested_roster(
                    &snapshot, &current
                ),
                Err(dof100_native_host::store::StoreError::RevisionConflict),
                "the host has no serialized token proving this current nonzero source view version"
            );
        } else {
            dof100_native_host::selection_session::validate_requested_roster(&snapshot, &current)
                .unwrap();
        }
        let mut same_values = current.clone();
        same_values.state_json =
            serde_json::to_string_pretty(&same_values.state().unwrap()).unwrap();
        assert_eq!(same_values.state().unwrap(), current.state().unwrap());
        assert_eq!(
            dof100_native_host::selection_session::validate_requested_roster(
                &snapshot,
                &same_values
            ),
            Err(dof100_native_host::store::StoreError::RevisionConflict),
            "literal old roster JSON remains an original record CAS boundary"
        );
        assert_eq!(old.state().unwrap()["town_rest_seconds"], 600);
        let cache = &case["InputRestCache"];
        assert!(case["TickBefore"].as_i64().unwrap() - cache["Tick"].as_i64().unwrap() >= 12001);
        assert!(
            case["WorldSaves"].as_array().unwrap().is_empty(),
            "stale Unregister commit returns null; subsequent stable C4 creates no world write"
        );
        assert_eq!(case["InputRevision"], case["AfterRevision"]);
        let ack: CharacterRecord =
            serde_json::from_value(case["Captures"]["Ack"]["Selected"].clone()).unwrap();
        assert_eq!(
            ack, physical,
            "EnsureStarterEquipment returns current cached row after failed old Selected save"
        );
        assert_eq!(
            case["RestAfter"]["LeftMs"], 600000,
            "failed leave removes the old elapsed timer and new selected profile restores physical 600 seconds"
        );
        let (packets, _, _) = publications(case);
        let mut core = case.clone();
        core["Frames"] = case["CoreFrames"].clone();
        frames += compare_stream(&core, &packets);
    }
    println!(
        "NATIVE_SELECTION_STALE_ROSTER_CSHARP_PASS cases={} frames={frames} requested=old-Roster Unregister=null-CAS Starter=fresh-cache rest=physical-retained",
        cases.len()
    );
}
