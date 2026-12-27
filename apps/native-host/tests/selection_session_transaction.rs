use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    arad_progress::ObservedAradCampaignEntropy,
    arad_state::AradAccountState,
    guild::GuildRuntime,
    room_loading::RoomRuntime,
    selection_session::{
        RequestedRoster, SelectionContext, SelectionServiceStage, SelectionSessionState, execute,
        execute_observed, execute_observed_requested, fixed_view_revision,
    },
    store::{
        AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlConfig,
        NativeMysqlStore, StoreError, TownRestOperation,
    },
    town_rest::{TownRestCache, TownRestClock, TownRestContext},
    town_rest_session,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{cell::Cell, io::Read};
#[path = "support/character_rename_tcp.rs"]
mod character_rename_tcp;
#[path = "selection_packets.rs"]
mod packet_support;
#[path = "support/roster_status_tcp.rs"]
mod roster_status_tcp;
#[path = "support/selection_fault_tcp.rs"]
mod selection_fault_tcp;
#[path = "support/selection_transport_tcp.rs"]
mod selection_transport_tcp;

fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        value["Game"]["SelectionPackets"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    value
}

fn source_entropy(case: &Value) -> ObservedAradCampaignEntropy {
    let owner = case["Account"]["Id"].as_str().unwrap();
    let campaign = |globals: &Value| {
        AradAccountState::read_native(globals["AdventureAccounts"][owner]["AradState"].as_str())
            .unwrap()
            .campaign
    };
    let before = campaign(&case["InputGlobals"]);
    let after = campaign(&case["AfterGlobals"]);
    // Only original random outcomes cross the replay boundary. World saves,
    // roster, clocks, receipts and every deterministic campaign field do not.
    let daily = after.day > before.day;
    let weekly = after.week > before.week;
    ObservedAradCampaignEntropy {
        limit_region: daily.then_some(after.limit_region),
        daily_attributes: if daily {
            after.daily_attributes
        } else {
            Default::default()
        },
        formation: if weekly {
            after.formation
        } else {
            Default::default()
        },
    }
}

// The original runtime clock is monotonic. SQL records constrain its current
// value to the actual observed dispatch window; UTC is never substituted.
fn unregister_tick(case: &Value, cache: Option<&TownRestCache>) -> i64 {
    let before = case["TickBefore"].as_i64().unwrap();
    if case["FaultInjected"] == true || matches!(case["Variant"].as_u64(), Some(5 | 6 | 8 | 12)) {
        return before;
    }
    let Some(cache) = cache.filter(|c| c.left_ms > 0) else {
        return before;
    };
    let first = &case["WorldSaves"][0];
    let row: CharacterRecord = serde_json::from_value(first["Row"].clone()).unwrap();
    let seconds = dof100_native_host::town_rest::rest_seconds(&row).unwrap();
    let tick = before.max(cache.tick + cache.left_ms - i64::from(seconds) * 1000);
    assert!(
        tick <= case["Captures"]["Ack"]["Tick"].as_i64().unwrap(),
        "actual Unregister current is inside observed source dispatch"
    );
    assert_eq!(cache.current(tick), seconds);
    tick
}

fn encode_continuing(
    bytes: &mut Vec<u8>,
    sequence: &mut u16,
    packet: &dof100_native_host::town_entry::EntryPacket,
) {
    let current = if packet.compressed {
        0
    } else {
        let current = *sequence;
        *sequence = sequence.wrapping_add(1);
        current
    };
    bytes.extend(
        dof100_wire::encode_native_server_packet(
            dof100_wire::MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            current,
            &packet.body,
            packet.compressed,
        )
        .unwrap(),
    );
}

#[test]
#[ignore = "actual repeated C4 session uses Unregister's independently saved world and preserves same-owner HUD; GitHub Actions only"]
fn actual_csharp_selection_session_sql_warm_unregister_and_hud_cache() {
    let source = source();
    let family = &source["Game"]["SelectionWarm"];
    let cases = family["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(family["OtherCases"].as_array().unwrap())
        .chain(family["StaleCases"].as_array().unwrap())
        .chain(family["PositiveCases"].as_array().unwrap())
        .chain(family["HeaderCases"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(cases.len(), 13);
    let (store, mut sql) = database();
    let mut rest_saves = 0;
    let mut rejected_rest = 0;
    let mut total_frames = 0;
    for case in cases.iter().copied() {
        assert!(case["Error"].is_null());
        let (snapshot, all) = seed(&mut sql, case);
        let initial = state(snapshot, case);
        let old = initial.selected.as_ref().unwrap().id;
        let owner = initial.snapshot.account.id.clone();
        let initial_phase = initial.runtime.phase.clone();
        let mut rest: Option<TownRestCache> =
            serde_json::from_value(case["InputRestCache"].clone()).unwrap();
        let leave_tick = unregister_tick(case, rest.as_ref());
        let profile_tick = case["Captures"]["TownProfile"]["Rest"]["Tick"].as_i64();
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: serde_json::from_value::<CharacterRecord>(case["Input"].clone())
                .unwrap()
                .id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: case["InputOptionsDue"].as_bool().unwrap(),
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let mut sequence = u16::try_from(case["InputSequence"].as_u64().unwrap()).unwrap();
        let mut bytes = Vec::new();
        let mut seen = 0;
        let mut unregistered = false;
        if case["FaultInjected"] == true {
            sql.query_drop(format!("CREATE TRIGGER selection_warm_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={old} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual warm unregister rest save rejected'; END IF; END")).unwrap();
        }
        let entropy = source_entropy(case);
        let requested = RequestedRoster {
            row: serde_json::from_value(
                case["InputSessionRoster"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["Id"].as_u64() == Some(u64::from(context.target)))
                    .unwrap()
                    .clone(),
            )
            .unwrap(),
            fixed_revision: case["InputRequestedFixedRevision"].as_i64(),
        };
        let source_current_revision = case["InputCurrentFixedRevision"].as_i64();
        assert_eq!(
            fixed_view_revision(&initial.snapshot, &owner).unwrap(),
            source_current_revision
        );
        let revision_matches = requested.fixed_revision == source_current_revision;
        let stale = matches!(case["Variant"].as_u64(), Some(5 | 6 | 8 | 12));
        if matches!(case["Variant"].as_u64(), Some(7 | 8)) {
            let pool = &initial.snapshot.globals["AccountFixedMaterials"][owner.as_str()];
            assert_eq!(pool["Counts"][0].as_i64(), Some(1));
            assert!(source_current_revision.is_some());
            assert_eq!(revision_matches, case["Variant"] == 7);
        }
        if matches!(case["Variant"].as_u64(), Some(9..=12)) {
            let physical: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
            if stale {
                assert_ne!(requested.row.state_json, physical.state_json);
                assert_eq!(
                    requested.row.state().unwrap(),
                    physical.state().unwrap(),
                    "equal JSON values are not equal raw CAS"
                );
            } else {
                assert_eq!(requested.row.state_json, physical.state_json);
                assert_ne!(requested.row, physical, "actual newer role header only");
            }
        }
        let result = execute_observed_requested(
            &store,
            initial,
            &context,
            &requested,
            &entropy,
            || clock.get(),
            |publication, working| {
                if publication.stage == SelectionServiceStage::Unregister {
                    assert!(!unregistered);
                    unregistered = true;
                    let mut physical = if stale {
                        working.selected.clone()
                    } else {
                        working.selected.as_ref().map(|row| {
                            dof100_native_host::selection_switch::source_selected_physical(
                                &working.snapshot,
                                row,
                            )
                            .unwrap()
                        })
                    };
                    assert_eq!(
                        working.selected.as_ref(),
                        Some(&requested.row),
                        "actual requested roster row is installed before Unregister"
                    );
                    let step = town_rest_session::leave_registered_with_revision(
                        &store,
                        &owner,
                        old,
                        &mut physical,
                        &mut rest,
                        &TownRestContext {
                            phase: &initial_phase,
                            current_owner: true,
                            clock: TownRestClock {
                                current_tick: leave_tick,
                                reset_tick: leave_tick,
                            },
                            now: clock.get(),
                            store_ok: true,
                        },
                        revision_matches && !stale,
                    )?;
                    if let Some(step) = step {
                        assert_eq!(
                            step.failed_save.is_some(),
                            case["FaultInjected"] == true || stale,
                            "old-role failed rest save is caught while the new Selected survives"
                        );
                        if step.failed_save.is_some() {
                            rejected_rest += 1;
                        }
                        assert!(step.packets.is_empty());
                        if let Some(snapshot) = step.snapshot {
                            let first = &case["WorldSaves"][0];
                            assert_eq!(snapshot.revision, first["Revision"].as_i64().unwrap());
                            assert_eq!(snapshot.globals, first["Globals"]);
                            equal(
                                &step.character,
                                &serde_json::from_value(first["Row"].clone()).unwrap(),
                                "Unregister's actual physical rest save",
                            );
                            working.snapshot = snapshot;
                            working.selected = physical
                                .as_ref()
                                .map(|row| {
                                    dof100_native_host::selection_switch::source_selected_runtime(
                                        &working.snapshot,
                                        row,
                                    )
                                })
                                .transpose()?;
                            rest_saves += 1;
                        }
                    }
                    assert!(
                        rest.is_none(),
                        "original Unregister removes the timer before its store attempt"
                    );
                }
                for packet in &publication.packets {
                    if let Some((key, capture)) = case["Captures"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .find(|(_, c)| c["Index"].as_u64() == Some(seen))
                    {
                        assert_eq!(
                            publication.state.snapshot.revision,
                            capture["Revision"].as_i64().unwrap(),
                            "warm source world at {key}"
                        );
                        assert_eq!(
                            publication.state.snapshot.globals, capture["Globals"],
                            "warm source globals at {key}"
                        );
                        equal(
                            publication.state.selected.as_ref().unwrap(),
                            &serde_json::from_value(capture["Selected"].clone()).unwrap(),
                            key,
                        );
                    }
                    if packet.class == 0 && packet.opcode == 2 && packet.body.first() == Some(&1) {
                        // Source ApplyTownRest creates/restores the timer while
                        // building a real full profile and resets only Display.
                        let tick = profile_tick.unwrap_or(leave_tick);
                        rest = town_rest_session::profile(
                            publication.state.selected.as_ref(),
                            &publication.state.runtime.phase,
                            rest.as_ref(),
                            tick,
                            !packet.body.is_empty(),
                        )?;
                    }
                    encode_continuing(&mut bytes, &mut sequence, packet);
                    seen += 1;
                }
                if publication.stage == SelectionServiceStage::Area {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        sql.query_drop("DROP TRIGGER IF EXISTS selection_warm_leave_fault")
            .unwrap();
        assert!(unregistered);
        assert!(result.completed && !result.close_transport && result.failure.is_none());
        assert!(result.caught.is_empty());
        let mut core = case.clone();
        core["Frames"] = case["CoreFrames"].clone();
        compare_bytes(bytes, &core);
        total_frames += seen;
        final_state(&store, &mut sql, case, &result.state);
        assert_eq!(
            result.state.runtime,
            serde_json::from_value::<RoomRuntime>(case["Runtime"].clone()).unwrap(),
            "complete same-session source runtime"
        );
        let selected = result.state.selected.as_ref().unwrap();
        let physical = dof100_native_host::selection_switch::source_selected_physical(
            &result.state.snapshot,
            selected,
        )
        .unwrap();
        let tick = case["PostTick"]
            .as_i64()
            .unwrap_or(case["TickAfter"].as_i64().unwrap());
        let mut step = town_rest_session::prepare_step(
            &store,
            &result.state.snapshot,
            &physical,
            rest.as_ref(),
            TownRestOperation::Update,
            &TownRestContext {
                phase: "Town",
                current_owner: true,
                clock: TownRestClock {
                    current_tick: tick,
                    reset_tick: tick,
                },
                now: clock.get(),
                store_ok: true,
            },
        )
        .unwrap();
        assert!(
            step.snapshot.is_none(),
            "positive running rest's common update is a session publication only"
        );
        assert!(step.failed_save.is_none());
        step.before_publish(tick);
        // Common post-dispatch publications continue the same connection;
        // compressed core frames did not advance its native sequence.
        let mut bytes = Vec::new();
        for packet in &step.packets {
            encode_continuing(&mut bytes, &mut sequence, packet);
        }
        step.after_publish(tick);
        let mut post = case.clone();
        post["Frames"] = case["PostFrames"].clone();
        compare_bytes(bytes, &post);
        assert_eq!(
            serde_json::to_value(&step.cache).unwrap(),
            case["RestAfter"],
            "actual post-core timer display and trusted tick"
        );
        equal(
            &step.character,
            &physical,
            "post-core running rest preserves role",
        );
        let hud = result.state.adventure.as_ref().unwrap();
        let expected = &case["AdventureAfter"];
        assert_eq!(u64::from(hud.owner), expected["Owner"].as_u64().unwrap());
        assert_eq!(
            serde_json::to_value(&hud.progress).unwrap(),
            expected["Progress"]
        );
        assert_eq!(
            hud.challenges,
            STANDARD
                .decode(expected["Challenge1763"].as_str().unwrap())
                .unwrap()
        );
        assert_eq!(
            hud.mastery_level,
            expected["MasteryLevel"].as_u64().unwrap() as u32
        );
        assert_eq!(
            hud.last_mastery_experience,
            expected["LastExperience"].as_u64().unwrap()
        );
    }
    assert_eq!(rest_saves, 6);
    assert_eq!(rejected_rest, 5);
    println!(
        "NATIVE_SELECTION_WARM_SQL_CSHARP_PASS cases={} frames={total_frames} Unregister-saves={rest_saves} rejected-rest={rejected_rest} updated-world=callback-adopted HUD=identity-aware post=independent stale=raw+hidden-fixed",
        cases.len()
    );
}
fn database() -> (NativeMysqlStore, Conn) {
    let name = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_rest_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("selection service schema {error}"),
    };
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&name))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    (store, sql)
}
fn seed(sql: &mut Conn, case: &Value) -> (NativeAccountSnapshot, Vec<CharacterRecord>) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let accounts: Vec<AccountRecord> = serde_json::from_value(case["AllAccounts"].clone()).unwrap();
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let all: Vec<CharacterRecord> = serde_json::from_value(case["AllCharacters"].clone()).unwrap();
    for (ordinal, row) in all.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    let snapshot = NativeAccountSnapshot {
        revision: case["InputRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
        globals: case["InputGlobals"].clone(),
    };
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    for doc in case["DocumentsBefore"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Payload"].to_string()}).unwrap();
    }
    (snapshot, all)
}
fn state(snapshot: NativeAccountSnapshot, case: &Value) -> SelectionSessionState {
    let auction = if case["InputAuctionCache"].is_null() {
        None
    } else {
        Some(JourneyDocument {
            revision: case["DocumentsBefore"]
                .as_array()
                .unwrap()
                .iter()
                .find(|d| d["Key"] == "auction-mailbox")
                .map_or(0, |document| document["Revision"].as_i64().unwrap()),
            document: Some(case["InputAuctionCache"].clone()),
        })
    };
    SelectionSessionState {
        snapshot,
        selected: (!case["InputSelected"].is_null())
            .then(|| serde_json::from_value(case["InputSelected"].clone()).unwrap()),
        runtime: if case["InputRuntime"].is_null() {
            RoomRuntime {
                phase: "Roster".to_owned(),
                ..RoomRuntime::default()
            }
        } else {
            serde_json::from_value(case["InputRuntime"].clone()).unwrap()
        },
        adventure: packet_support::old_adventure(case),
        auction,
        guild_circles: Value::Null,
        scene_guild: u32::MAX,
        scene_circle: u32::MAX,
        arad_refresh_at: case["InputAdventure"]["AradRefreshAt"]
            .as_i64()
            .unwrap_or(0),
        entry_quest_sync_pending: case["InputQuestPending"].as_bool().unwrap_or(false),
    }
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "role values {label}"
    );
    let mut metadata = expected.clone();
    metadata.state_json = actual.state_json.clone();
    assert_eq!(actual, &metadata, "complete role metadata {label}");
}
fn clock_after_area(case: &Value) -> i64 {
    let captured = &case["Captures"]["Adventure"];
    let owner = case["Account"]["Id"].as_str().unwrap();
    let before = case["InputGlobals"]["AdventureAccounts"][owner]["ChallengeState"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    let after = captured["Globals"]["AdventureAccounts"][owner]["ChallengeState"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    after["Finished"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| before["Finished"].get(*key).is_none())
        .filter_map(|(_, date)| date.as_i64())
        .min()
        .unwrap_or_else(|| captured["Now"].as_i64().unwrap())
}
fn compare_documents(sql: &mut Conn, case: &Value) {
    let rows: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let expected = case["DocumentsAfter"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (key, revision, raw) in rows {
        let source = expected
            .iter()
            .find(|d| d["Key"].as_str() == Some(&key))
            .unwrap();
        assert_eq!(
            revision,
            source["Revision"].as_i64().unwrap(),
            "independent document CAS {key}"
        );
        let mut value: Value = serde_json::from_str(&raw).unwrap();
        if key == "auction-mailbox" {
            for mail in value["Mails"].as_array_mut().unwrap() {
                let expected = source["Payload"]["Mails"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|m| m["Id"] == mail["Id"])
                    .unwrap();
                for field in ["CreatedAt", "ExpiresAt"] {
                    let actual = mail[field].as_i64().unwrap();
                    let wanted = expected[field].as_i64().unwrap();
                    assert!(actual.abs_diff(wanted) <= 3, "source mail clock {field}");
                    mail[field] = expected[field].clone();
                }
            }
        }
        assert_eq!(
            value, source["Payload"],
            "entire document preserves unrelated owners {key}"
        );
    }
}
fn compare_bytes(bytes: Vec<u8>, case: &Value) {
    let mut cursor = std::io::Cursor::new(bytes);
    for (index, expected) in case["Frames"].as_array().unwrap().iter().enumerate() {
        let mut header = [0; 16];
        cursor.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&header);
        cursor.read_exact(&mut frame[16..]).unwrap();
        packet_support::compare(
            frame,
            &STANDARD.decode(expected.as_str().unwrap()).unwrap(),
            &format!("service {} frame{index}", case["Name"]),
        );
    }
    assert_eq!(
        cursor.position() as usize,
        cursor.get_ref().len(),
        "no extra source packet"
    );
}
fn final_state(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    result: &SelectionSessionState,
) {
    assert_eq!(
        store.world_revision().unwrap(),
        case["AfterRevision"].as_i64().unwrap(),
        "per-source world save count"
    );
    assert_eq!(
        store.world_globals().unwrap(),
        case["AfterGlobals"],
        "all source world stages"
    );
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY character_id")
        .unwrap();
    let expected = case["AfterCharacters"].as_array().unwrap();
    assert_eq!(roles.len(), expected.len());
    for role in roles {
        let row: CharacterRecord = serde_json::from_str(&role).unwrap();
        equal(
            &row,
            &serde_json::from_value(
                expected
                    .iter()
                    .find(|v| v["Id"].as_u64() == Some(u64::from(row.id)))
                    .unwrap()
                    .clone(),
            )
            .unwrap(),
            "all physical roles",
        );
    }
    let selected = result.selected.as_ref().unwrap();
    let physical: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
    let expected =
        dof100_native_host::selection_switch::source_selected_runtime(&result.snapshot, &physical)
            .unwrap();
    equal(selected, &expected, "final runtime distinct from physical");
    if case["Error"].is_null() || case["BreakAt"] == "Ready" {
        assert_eq!(
            result.scene_guild,
            case["Scene"]["Guild"].as_u64().unwrap() as u32
        );
        assert_eq!(
            result.scene_circle,
            case["Scene"]["Circle"].as_u64().unwrap() as u32
        );
    } else {
        assert_eq!(
            result.scene_guild,
            u32::MAX,
            "pre-guild abort preserves the previous scene"
        );
        assert_eq!(
            result.scene_circle,
            u32::MAX,
            "pre-guild abort preserves the previous circle"
        );
    }
    compare_documents(sql, case);
}

fn transport_boundary(
    name: &str,
    packet: &dof100_native_host::town_entry::EntryPacket,
    backpack: bool,
) -> bool {
    match name {
        "Ack" => packet.class == 1 && packet.opcode == 4,
        "Select" => packet.class == 0 && packet.opcode == 108,
        "Area" => packet.class == 0 && packet.opcode == 23,
        "Adventure" => packet.class == 0 && packet.opcode == 1763,
        "Details" => packet.class == 0 && packet.opcode == 1437,
        "AfterMail" => packet.class == 0 && packet.opcode == 1361,
        "Ready" => packet.class == 0 && packet.opcode == 1 && backpack,
        _ => panic!("unknown source transport boundary"),
    }
}

#[test]
#[ignore = "actual original C4 native WriteAsync IOException at seven boundaries; GitHub Actions only"]
fn actual_csharp_selection_session_sql_transport_prefix_and_durable_cache() {
    let source = source();
    let family = &source["Game"]["SelectionTransport"];
    assert_eq!(
        family["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = family["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    let (store, mut sql) = database();
    let mut total_frames = 0;
    for case in cases {
        assert_eq!(case["Error"], "IOException");
        assert_eq!(case["TransportFailed"], true);
        let (snapshot, all) = seed(&mut sql, case);
        let initial = state(snapshot, case);
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: serde_json::from_value::<CharacterRecord>(case["Input"].clone())
                .unwrap()
                .id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let boundary = case["BreakAt"].as_str().unwrap();
        let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
        let mut rejected = false;
        let mut successful = 0;
        let entropy = source_entropy(case);
        let result = execute_observed(
            &store,
            initial,
            &context,
            &entropy,
            || clock.get(),
            |publication, _| {
                for packet in &publication.packets {
                    assert!(
                        !rejected,
                        "source aborts immediately after its own output failure"
                    );
                    writer
                        .write_packet(
                            dof100_wire::MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                        .unwrap();
                    if transport_boundary(
                        boundary,
                        packet,
                        publication.state.runtime.backpack_init_sent,
                    ) {
                        rejected = true;
                        return Err(StoreError::Unavailable);
                    }
                    successful += 1;
                }
                if publication.stage == SelectionServiceStage::Area
                    && !case["Captures"]["Adventure"].is_null()
                {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details
                    && !case["Captures"]["AfterMail"].is_null()
                {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        assert!(rejected && result.close_transport && !result.completed);
        assert!(result.caught.is_empty());
        assert_eq!(result.failure.unwrap().error, StoreError::Unavailable);
        assert_eq!(successful, case["Frames"].as_array().unwrap().len());
        let encoded = writer.into_inner();
        let mut offset = 0;
        for _ in 0..successful {
            offset +=
                u32::from_le_bytes(encoded[offset + 3..offset + 7].try_into().unwrap()) as usize;
        }
        compare_bytes(encoded[..offset].to_vec(), case);
        packet_support::compare(
            encoded[offset..].to_vec(),
            &STANDARD
                .decode(case["AttemptedFrame"].as_str().unwrap())
                .unwrap(),
            &format!("attempted original {boundary}"),
        );
        final_state(&store, &mut sql, case, &result.state);
        equal(
            result.state.selected.as_ref().unwrap(),
            &serde_json::from_value(case["FinalSelected"].clone()).unwrap(),
            "original Selected at failed native write",
        );
        // Only source SaveFile/SaveAuctionState successes may advance these
        // ledgers. A send failure neither rolls them back nor loads SQL over
        // the newly adopted process-wide auction cache.
        let cached = result.state.auction.as_ref().unwrap();
        let mut cache = cached.document.as_ref().unwrap().clone();
        let expected = &case["AfterAuctionCache"];
        for mail in cache["Mails"].as_array_mut().unwrap() {
            let other = expected["Mails"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["Id"] == mail["Id"])
                .unwrap();
            for key in ["CreatedAt", "ExpiresAt"] {
                assert!(
                    mail[key]
                        .as_i64()
                        .unwrap()
                        .abs_diff(other[key].as_i64().unwrap())
                        <= 3
                );
                mail[key] = other[key].clone();
            }
        }
        assert_eq!(cache, *expected, "actual cached auction after {boundary}");
        let document = case["DocumentsAfter"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap();
        assert_eq!(cached.revision, document["Revision"].as_i64().unwrap());
        assert!(
            !result.state.entry_quest_sync_pending,
            "source sets pending only after final ready packet succeeds"
        );
        total_frames += successful;
    }
    println!(
        "NATIVE_SELECTION_TRANSPORT_SQL_CSHARP_PASS cases={} frames={total_frames} failures=real-original-WriteAsync prior-role+world+document=durable cache=adopted later-stages=stopped",
        cases.len()
    );
}
#[test]
#[ignore = "actual C# complete C4 migration service, all source frame boundaries, positive foreign pools and shared auction cache; GitHub Actions only"]
fn actual_csharp_selection_session_sql_all_stages_packets_runtime_and_cached_document() {
    let source = source();
    let family = &source["Game"]["SelectionPackets"];
    let cases = family["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(family["FixedCases"].as_array().unwrap())
        .chain(family["CachedCases"].as_array().unwrap());
    let (store, mut sql) = database();
    let mut count = 0;
    let mut frames = 0;
    let mut saved = 0;
    for case in cases {
        let (snapshot, all) = seed(&mut sql, case);
        let current = state(snapshot, case);
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: serde_json::from_value::<CharacterRecord>(case["Input"].clone())
                .unwrap()
                .id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
        let mut seen = 0;
        let entropy = source_entropy(case);
        let result = execute_observed(
            &store,
            current,
            &context,
            &entropy,
            || clock.get(),
            |publication, _working| {
                saved += usize::from(publication.wrote);
                for packet in &publication.packets {
                    if let Some((key, capture)) = case["Captures"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .find(|(_, c)| c["Index"].as_u64() == Some(seen))
                    {
                        assert_eq!(
                            publication.state.snapshot.revision,
                            capture["Revision"].as_i64().unwrap(),
                            "source world at {key}"
                        );
                        assert_eq!(
                            publication.state.snapshot.globals, capture["Globals"],
                            "source globals at {key}"
                        );
                        let expected: CharacterRecord =
                            serde_json::from_value(capture["Selected"].clone()).unwrap();
                        equal(publication.state.selected.as_ref().unwrap(), &expected, key);
                        assert_eq!(
                            publication.state.runtime.accepted_quests,
                            serde_json::from_value::<Vec<u32>>(capture["Accepted"].clone())
                                .unwrap(),
                            "source accepted at {key}"
                        );
                    }
                    writer
                        .write_packet(
                            dof100_wire::MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                        .unwrap();
                    seen += 1;
                }
                if publication.stage == SelectionServiceStage::Area {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        assert!(
            result.completed && !result.close_transport && result.failure.is_none(),
            "C4 service {} failed {:?}",
            case["Name"],
            result.failure
        );
        assert!(result.caught.is_empty());
        assert!(result.state.entry_quest_sync_pending);
        assert!(result.state.runtime.backpack_init_sent);
        assert_eq!(result.state.runtime.phase, "Town");
        final_state(&store, &mut sql, case, &result.state);
        compare_bytes(writer.into_inner(), case);
        frames += seen;
        count += 1;
    }
    assert_eq!(count, 21);
    assert!(saved > 25);
    println!(
        "NATIVE_SELECTION_SESSION_SQL_CSHARP_PASS cases={count} frames={frames} saves={saved} ack+select+ozma+area+adventure+mail=source boundaries=actual runtime+physical=separate auction=shared-cache"
    );
}

#[test]
#[ignore = "actual C# ten role failures and independent highest document failure; GitHub Actions only"]
fn actual_csharp_selection_session_sql_rejected_saves_and_transport_survivors() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 11);
    let (store, mut sql) = database();
    let mut count = 0;
    let mut continued = 0;
    let mut aborted = 0;
    for target in cases {
        let case = &target["Case"];
        let (snapshot, all) = seed(&mut sql, case);
        let current = state(snapshot, case);
        let id: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: id.id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        if target["Stage"] == "MailDocument" {
            sql.query_drop("CREATE TRIGGER selection_service_failure BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF OLD.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection mail document rejected'; END IF; END").unwrap();
        } else {
            sql.query_drop(format!("CREATE TRIGGER selection_service_failure BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} AND ({}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection stage save rejected'; END IF; END",id.id,target["SqlTriggerPredicate"].as_str().unwrap())).unwrap();
        }
        let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
        let entropy = source_entropy(case);
        let result = execute_observed(
            &store,
            current,
            &context,
            &entropy,
            || clock.get(),
            |publication, _working| {
                for packet in publication.packets {
                    writer
                        .write_packet(
                            dof100_wire::MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                        .unwrap();
                }
                if publication.stage == SelectionServiceStage::Area {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        sql.query_drop("DROP TRIGGER selection_service_failure")
            .unwrap();
        let source_failed = !case["Error"].is_null();
        assert_eq!(
            result.close_transport, source_failed,
            "source abort/continue {} actual {:?}",
            target["Stage"], result.failure
        );
        assert_eq!(result.failure.is_some(), source_failed);
        assert_eq!(result.completed, !source_failed);
        assert!(
            !result.caught.is_empty(),
            "must observe the real rejected save {}",
            target["Stage"]
        );
        final_state(&store, &mut sql, case, &result.state);
        compare_bytes(writer.into_inner(), case);
        count += 1;
        if source_failed {
            aborted += 1;
        } else {
            continued += 1;
        }
    }
    assert_eq!((count, continued, aborted), (11, 9, 2));
    // A send failure at the source ACK boundary keeps the already committed
    // guide repair but executes neither avatar/daily nor any town/mail save.
    let case = source["Game"]["SelectionPackets"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Variant"] == 4)
        .unwrap();
    let (snapshot, all) = seed(&mut sql, case);
    let current = state(snapshot, case);
    let guild = GuildRuntime::default();
    let id: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
    let context = SelectionContext {
        target: id.id,
        legacy_room: true,
        black_diamond: false,
        account_options_due: true,
        channel_reconnect: false,
        room_type: 128,
        all_characters: &all,
        guild_runtime: &guild,
    };
    let mut reached = false;
    let result = execute(
        &store,
        current,
        &context,
        || case["BeforeMillis"].as_i64().unwrap() / 1000,
        |publication, _working| {
            if publication.stage == SelectionServiceStage::Ack {
                reached = true;
                Err(StoreError::Unavailable)
            } else {
                assert!(publication.packets.is_empty());
                Ok(())
            }
        },
    );
    assert!(reached && result.close_transport && !result.completed);
    assert_eq!(result.failure.unwrap().stage, SelectionServiceStage::Ack);
    let ack = &case["Captures"]["Ack"];
    assert_eq!(
        store.world_revision().unwrap(),
        ack["Revision"].as_i64().unwrap()
    );
    assert_eq!(store.world_globals().unwrap(), ack["Globals"]);
    let physical = store
        .characters(&id.account_id)
        .unwrap()
        .into_iter()
        .find(|r| r.id == id.id)
        .unwrap();
    equal(
        &physical,
        &serde_json::from_value(ack["Row"].clone()).unwrap(),
        "ack failure preserves earlier guide save",
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        case["DocumentsBefore"].as_array().unwrap().len()
    );
    for (key, revision, payload) in documents {
        let before = case["DocumentsBefore"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"].as_str() == Some(&key))
            .unwrap();
        assert_eq!(revision, before["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            before["Payload"]
        );
    }
    println!(
        "NATIVE_SELECTION_SESSION_FAILURE_SQL_CSHARP_PASS cases={count} continued={continued} aborted={aborted} role+doc=actual-SQL-rejected transport=ack earlier-commits=durable later-saves=none"
    );
}

#[test]
#[ignore = "real C# and Rust HTTP/TCP stale positive-material roster C4; isolated MySQL; GitHub Actions only"]
fn actual_csharp_selection_stale_positive_roster_native_tcp() {
    run_native_selection_tcp("stale");
}

#[test]
#[ignore = "cold Arad independent SQL save failure/relogin/two-role native HTTP TCP; GitHub Actions only"]
fn actual_csharp_selection_cold_arad_native_tcp() {
    run_native_selection_tcp("cold");
}

#[test]
#[ignore = "ordinary authenticated channel handoff/reconnect and no-ticket rejection using native TCP; GitHub Actions only"]
fn actual_csharp_selection_ordinary_reconnect_native_tcp() {
    run_native_selection_tcp("reconnect");
}

#[test]
#[ignore = "C585 trusted handoff and real C36/C35/C16 area boundary; GitHub Actions only"]
fn actual_csharp_selection_reconnect_landing_native_tcp() {
    run_native_selection_tcp("landing");
}

#[test]
#[ignore = "opaque character extension raw and failed-save source native TCP, reserved known-field guard; GitHub Actions only"]
fn actual_csharp_selection_opaque_extension_native_tcp() {
    run_native_selection_tcp("opaque-raw");
    run_native_selection_tcp("opaque-fault");
    run_native_selection_tcp("opaque-guard");
}

#[test]
#[ignore = "positive fixed pool and opaque character fields under real stale roster native TCP; GitHub Actions only"]
fn actual_csharp_selection_opaque_positive_fixed_native_tcp() {
    run_native_selection_tcp("opaque-positive");
}

#[test]
#[ignore = "original PC reward account/character/day/rollback native MySQL TCP; GitHub Actions only"]
fn actual_csharp_pc_reward_native_tcp() {
    run_native_selection_tcp("pc-reward");
}

#[test]
#[ignore = "original PC reward grade/day receipts against independent MySQL; GitHub Actions only"]
fn actual_csharp_pc_reward_grades_sql() {
    use dof100_native_host::pc_rewards::{self, PcRewardGrade};
    use dof100_native_host::premium_state::PcClaimView;
    let source = source();
    let family = &source["Game"]["SelectionWarm"]["PcRewardGrades"]["Cases"];
    assert_eq!(family.as_array().unwrap().len(), 9);
    let (store, mut sql) = database();
    let mut steps = 0;
    let mut grants = 0;
    let mut stale = 0;
    for case in family.as_array().unwrap() {
        for op in case["Steps"].as_array().unwrap() {
            let (snapshot, _) = seed(&mut sql, op);
            let physical = &snapshot.characters[0];
            let requested = RequestedRoster::from_physical(&snapshot, physical).unwrap();
            let grade = match op["Grade"].as_u64().unwrap() {
                0 => PcRewardGrade::None,
                1 => PcRewardGrade::Legendary,
                2 => PcRewardGrade::Epic,
                3 => PcRewardGrade::RoomOnly,
                _ => panic!("source grade"),
            };
            let opcode = op["Opcode"].as_u64().unwrap() as u16;
            let request_now = op["RequestNow"].as_i64().unwrap();
            let stock_now = op["StockNow"].as_i64().unwrap();
            let candidate =
                pc_rewards::plan(&snapshot, &requested, grade, opcode, request_now, stock_now)
                    .unwrap();
            assert_eq!(
                candidate.is_some(),
                op["Accepted"].as_bool().unwrap(),
                "grade {} case {} op {opcode}",
                op["Grade"],
                case["Variant"]
            );
            if request_now != stock_now {
                assert!(candidate.is_none());
                stale += 1;
            }
            if let Some(grant) = candidate {
                assert_eq!(grant.slot, op["Grant"]["Slot"].as_i64().unwrap() as i32);
                assert_eq!(grant.item, op["Grant"]["Item"].as_i64().unwrap());
                assert_eq!(grant.count, op["Grant"]["Count"].as_i64().unwrap());
                store
                    .save_native_world_stage(&snapshot, &grant.character, &grant.globals, true)
                    .unwrap();
                grants += 1;
            }
            let saved = store.account_snapshot(&snapshot.account.id).unwrap();
            let expected: CharacterRecord = serde_json::from_value(op["Final"].clone()).unwrap();
            equal(&saved.characters[0], &expected, "PC grade durable role");
            assert_eq!(saved.revision, op["AfterRevision"].as_i64().unwrap());
            assert_eq!(saved.globals, op["AfterGlobals"]);
            if op["Accepted"] == false {
                assert_eq!(
                    saved.characters[0], *physical,
                    "PC grade denied raw unchanged"
                );
                assert_eq!(saved.revision, snapshot.revision);
            }
            assert_eq!(
                serde_json::to_value(
                    PcClaimView::read(&saved.globals, &snapshot.account.id, stock_now)
                        .unwrap()
                        .receipt
                )
                .unwrap(),
                op["Claim"]
            );
            steps += 1;
        }
    }
    assert_eq!((steps, stale), (27, 9));
    println!(
        "NATIVE_PC_REWARD_GRADES_SQL_CSHARP_PASS cases=9 steps={steps} grants={grants} stale-day={stale} old-receipts=true future=true grade-distinction=true"
    );
}

#[test]
#[ignore = "first-ever cold Arad successful C4 and fresh-host re-login; GitHub Actions only"]
fn actual_csharp_selection_cold_arad_clean_relogin_tcp() {
    run_native_selection_tcp("cold-clean");
}

#[test]
#[ignore = "actual C8 timeout, duplicate requests and parallel authenticated roster; GitHub Actions only"]
fn actual_csharp_selection_early_roster_wait_tcp() {
    run_native_selection_tcp("login-wait");
}

#[test]
#[ignore = "actual simultaneous C585 single use, disconnected replay and fresh approval; GitHub Actions only"]
fn actual_csharp_selection_login_replay_race_tcp() {
    run_native_selection_tcp("login-race");
}

#[test]
#[ignore = "real same-role C4 repeated native host with rest save/failure, shared cache and re-login; GitHub Actions only"]
fn actual_csharp_selection_same_role_warm_native_tcp() {
    run_native_selection_tcp("same-role-warm");
    run_native_selection_tcp("same-role-warm-fault");
}

#[test]
#[ignore = "actual same-character competing peer, old socket late requests and authorized owner handover; GitHub Actions only"]
fn actual_csharp_selection_unique_online_owner_tcp() {
    run_native_selection_tcp("online-owner");
}

#[test]
#[ignore = "actual same-account cross-role C4 private/shared state, old rest save/failure and re-login; GitHub Actions only"]
fn actual_csharp_selection_cross_role_native_tcp() {
    run_native_selection_tcp("cross-role");
    run_native_selection_tcp("cross-role-fault");
}

#[test]
#[ignore = "real all stale roster raw/header/hidden revision cases with fresh re-login; GitHub Actions only"]
fn actual_csharp_selection_all_stale_roster_native_tcp() {
    for variant in 0..7 {
        run_native_selection_tcp(&format!("stale-family-{variant}"));
    }
}

fn run_native_selection_tcp(mode: &str) {
    let stale_variant = mode
        .strip_prefix("stale-family-")
        .map(|number| number.parse::<usize>().unwrap());
    let stale_family = stale_variant.is_some();
    let cross_role = mode.starts_with("cross-role");
    let cross_fault = mode == "cross-role-fault";
    let online_owner = mode == "online-owner";
    let same_role_warm = mode.starts_with("same-role-warm");
    let warm_fault = mode == "same-role-warm-fault";
    let login_race = mode == "login-race";
    let login_wait = mode == "login-wait" || login_race;
    let cold_clean = mode == "cold-clean";
    let cold = mode == "cold" || cold_clean;
    let landing = mode == "landing";
    let pc_reward = mode == "pc-reward";
    let opaque_positive = mode == "opaque-positive";
    let opaque = mode.starts_with("opaque-") && !opaque_positive;
    let opaque_guard = mode == "opaque-guard";
    let reconnect = mode == "reconnect" || landing;
    use dof100_native_host::{
        auth::{AuthService, PendingLogins},
        auth_http::{AuthHttpServer, HostClock},
        game::{NativeGameConfig, NativeGameServer},
    };
    use std::{
        io::{self, Write},
        net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicI64, AtomicU64, Ordering},
        },
        time::Duration,
    };

    struct Clock {
        now: AtomicU64,
        tick: AtomicI64,
    }
    impl HostClock for Clock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.now.load(Ordering::SeqCst))
        }
        fn monotonic_millis(&self) -> io::Result<i64> {
            Ok(self.tick.load(Ordering::SeqCst))
        }
    }
    fn http(address: SocketAddr, body: &[u8]) -> Vec<u8> {
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(
            stream,
            "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();
        let mut reply = Vec::new();
        stream.read_to_end(&mut reply).unwrap();
        reply
    }
    fn frame(stream: &mut TcpStream) -> Vec<u8> {
        let mut header = [0u8; 16];
        stream.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut bytes = vec![0; size];
        bytes[..16].copy_from_slice(&header);
        stream.read_exact(&mut bytes[16..]).unwrap();
        bytes
    }

    let source = source();
    let case = if let Some(variant) = stale_variant {
        &source["Game"]["SelectionWarm"]["StaleFamilyTcpCases"][variant]
    } else {
        &source["Game"]["SelectionWarm"][match mode {
            "cold" => "ColdTcpCase",
            "cold-clean" => "ColdCleanTcpCase",
            "login-wait" => "LoginWaitTcpCase",
            "login-race" => "LoginReplayRaceTcpCase",
            "same-role-warm" => "SameRoleWarmTcpCase",
            "same-role-warm-fault" => "SameRoleWarmFaultTcpCase",
            "online-owner" => "OnlineOwnerTcpCase",
            "cross-role" => "CrossRoleTcpCase",
            "cross-role-fault" => "CrossRoleFaultTcpCase",
            "reconnect" => "ReconnectTcpCase",
            "landing" => "ReconnectLandingTcpCase",
            "opaque-raw" => "OpaqueRawTcpCase",
            "opaque-fault" => "OpaqueFaultTcpCase",
            "opaque-guard" => "OpaqueReservedTcpCase",
            "opaque-positive" => "OpaquePositiveTcpCase",
            "pc-reward" => "PcRewardTcpCase",
            _ => "TcpCase",
        }]
    };
    if cold {
        assert_eq!(case["InputRoster"].as_array().unwrap().len(), 2);
        let owner = case["Account"]["Id"].as_str().unwrap();
        assert_eq!(
            AradAccountState::read_native(
                case["InputGlobals"]["AdventureAccounts"][owner]["AradState"].as_str()
            )
            .unwrap(),
            AradAccountState::default()
        );
    } else if !reconnect
        && !opaque
        && !login_wait
        && !same_role_warm
        && !online_owner
        && !cross_role
        && !pc_reward
        && !stale_family
    {
        assert!(case["RequestedFixedRevision"].as_i64().is_some());
        assert_ne!(case["RequestedFixedRevision"], case["CurrentFixedRevision"]);
    }
    let (store, mut sql) = database();
    let (initial, _) = seed(&mut sql, case);
    let initial_row = initial.characters.first().unwrap().clone();
    let initial_revision = initial.revision;
    let initial_globals = initial.globals.clone();
    let initial_rows = initial.characters.clone();
    let owner = initial.account.id;
    let mut store = Arc::new(store);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let start_hosts = |store: Arc<NativeMysqlStore>| {
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store,
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        (auth, auth_address, game, address)
    };
    let (mut auth, mut auth_address, mut game, mut address) = start_hosts(Arc::clone(&store));
    let mut connection = None;
    let mut suspended_connection: Option<TcpStream> = None;
    let mut compared = 0;
    let mut selections = 0;
    let mut mutations = 0;
    let mut checkpoints = 0;
    let mut opaque_rejects = 0;
    let mut last_landing_checkpoint: Option<(i64, Value, CharacterRecord)> = None;
    let mut pc_checkpoint = (initial_revision, initial_globals.clone(), initial_rows);
    let mut exits = 0;
    let mut warm_initial_cache: Option<Value> = None;
    let mut cross_initial_roles: Option<Vec<CharacterRecord>> = None;
    let mut stale_external: Option<(CharacterRecord, CharacterRecord, i64)> = None;
    let mut stale_repeated: Option<(CharacterRecord, i64)> = None;
    let mut last_owner_checkpoint: Option<(i64, Value, CharacterRecord, Value)> = None;
    let mut first_arad = None;
    let mut first_source_raw: Option<String> = None;
    let mut first_actual_raw: Option<String> = None;
    let mut host_restarts = 0;
    let operations = case["Operations"].as_array().unwrap();
    for (index, operation) in operations.iter().enumerate() {
        clock
            .now
            .store(operation["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(operation["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        match operation["Kind"].as_str().unwrap() {
            "http" => {
                let body = STANDARD
                    .decode(operation["Body"].as_str().unwrap())
                    .unwrap();
                let response = STANDARD
                    .decode(operation["Response"].as_str().unwrap())
                    .unwrap();
                assert_eq!(http(auth_address, &body), response);
            }
            "connect" => {
                let connected = TcpStream::connect(address).unwrap();
                connected
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .unwrap();
                connected.set_nodelay(true).unwrap();
                connection = Some(connected);
                for expected in operation["Responses"].as_array().unwrap() {
                    assert_eq!(
                        frame(connection.as_mut().unwrap()),
                        STANDARD.decode(expected.as_str().unwrap()).unwrap()
                    );
                    compared += 1;
                }
            }
            "send" | "exchange" | "close-exchange" => {
                let request = STANDARD
                    .decode(operation["Request"].as_str().unwrap())
                    .unwrap();
                let stream = connection.as_mut().unwrap();
                for chunk in request.chunks(3) {
                    stream.write_all(chunk).unwrap();
                }
                if login_wait && operation["Kind"] == "send" {
                    // Allow the dispatcher to consume C8 at the recorded
                    // clock before moving time for the next source operation.
                    std::thread::sleep(Duration::from_millis(30));
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                    if opaque_guard {
                        // Original Source can consume these known fields. Rust
                        // deliberately must not treat them as opaque extension data.
                        let expected = STANDARD
                            .decode(operation["Responses"][0].as_str().unwrap())
                            .unwrap();
                        assert_eq!(&expected[..3], &[1, 4, 0]);
                        assert_eq!(expected[16], 1);
                        let reply = frame(stream);
                        assert_eq!(&reply[..3], &[1, 4, 0]);
                        assert_eq!(&reply[16..], &[0, 20, 0]);
                        let barrier = frame(stream);
                        assert_eq!(&barrier[..3], &[0, 146, 1]);
                        assert_eq!(&barrier[16..], &[0]);
                        let snapshot = store.account_snapshot(&owner).unwrap();
                        assert_eq!(snapshot.revision, initial_revision);
                        assert_eq!(snapshot.globals, initial_globals);
                        assert_eq!(snapshot.characters[0], initial_row);
                        assert!(dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(&initial_row).is_err());
                        let mut row = initial_row.clone();
                        let mut state = row.state().unwrap();
                        state.as_object_mut().unwrap().remove("hope_maze");
                        row.state_json = state.to_string();
                        assert!(dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(&row).is_err(),"source computed key must remain reserved");
                        state.as_object_mut().unwrap().remove("hope_ticket_123");
                        row.state_json = state.to_string();
                        assert!(dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(&row).is_ok(),"opaque nested reserved names are not top-level business fields");
                        opaque_rejects += 1;
                        break;
                    }
                }
                if let Some(expected) = operation["Responses"].as_array() {
                    for (n, expected) in expected.iter().enumerate() {
                        let actual = frame(stream);
                        let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
                        let opcode = u16::from_le_bytes(actual[1..3].try_into().unwrap());
                        if same_role_warm && selections == 2 && actual[0] == 1 && opcode == 4 {
                            let next = operations[index + 1..]
                                .iter()
                                .find(|op| op["Kind"] == "warm-checkpoint")
                                .unwrap();
                            let snapshot = store.account_snapshot(&owner).unwrap();
                            assert_eq!(
                                snapshot.revision,
                                next["Revision"].as_i64().unwrap(),
                                "old role rest save/rejection is resolved before repeat C4 ACK"
                            );
                            let expected: CharacterRecord =
                                serde_json::from_value(next["Row"].clone()).unwrap();
                            equal(
                                &snapshot.characters[0],
                                &expected,
                                "repeat C4 ACK follows physical rest boundary",
                            );
                        }
                        if stale_family && selections == 2 && actual[0] == 1 && opcode == 4 {
                            let next = operations[index + 1..]
                                .iter()
                                .find(|op| op["Kind"] == "stale-checkpoint")
                                .unwrap();
                            let snapshot = store.account_snapshot(&owner).unwrap();
                            assert_eq!(
                                snapshot.revision,
                                next["Revision"].as_i64().unwrap(),
                                "source stale roster CAS resolved before repeat ACK"
                            );
                            let expected: CharacterRecord =
                                serde_json::from_value(next["Row"].clone()).unwrap();
                            equal(
                                &snapshot.characters[0],
                                &expected,
                                "actual stale roster commit-before-ACK",
                            );
                        }
                        if cross_role && selections == 2 && actual[0] == 1 && opcode == 4 {
                            let next = operations[index + 1..]
                                .iter()
                                .find(|op| op["Kind"] == "cross-checkpoint")
                                .unwrap();
                            let snapshot = store.account_snapshot(&owner).unwrap();
                            assert_eq!(
                                snapshot.revision,
                                next["Revision"].as_i64().unwrap(),
                                "cross-role A physical rest save/rejection is resolved before B ACK"
                            );
                        }
                        if (cross_role || same_role_warm) && actual[0] == 0 && opcode == 99 {
                            // The full source run may have legitimate earlier
                            // mail for this role. Derive the independent count
                            // from the actual original live cache, not a fixed
                            // total or the current physical (possibly changed)
                            // mailbox document. The exact source frame is still
                            // compared below.
                            let kind = if cross_role {
                                "cross-checkpoint"
                            } else {
                                "warm-checkpoint"
                            };
                            let next = operations[index + 1..]
                                .iter()
                                .find(|op| op["Kind"] == kind)
                                .unwrap();
                            let now = operation["Now"].as_i64().unwrap() / 1000;
                            let mails = next["Cache"]["Mails"].as_array().unwrap();
                            let unread_for = |role: u16| {
                                let count = mails
                                    .iter()
                                    .filter(|mail| {
                                        let recipient = mail["ToAccount"].as_str().unwrap();
                                        mail["ToCharId"].as_u64() == Some(u64::from(role))
                                            && (recipient.is_empty() || recipient == owner)
                                            && mail["ExpiresAt"].as_i64().unwrap() > now
                                            && !mail["Read"].as_bool().unwrap()
                                    })
                                    .count();
                                count.min(usize::from(u16::MAX)) as u16
                            };
                            let unread = if cross_role {
                                let roles = store.account_snapshot(&owner).unwrap().characters;
                                assert_eq!(roles.len(), 2);
                                let active = usize::from(selections % 2 == 0);
                                assert_eq!(
                                    next["Active"].as_u64(),
                                    Some(u64::from(roles[active].id))
                                );
                                let count = unread_for(roles[active].id);
                                assert_ne!(
                                    count,
                                    unread_for(roles[1 - active].id),
                                    "cross-role fixture must distinguish the two unread counts"
                                );
                                count
                            } else {
                                unread_for(initial_row.id)
                            };
                            assert_eq!(
                                &expected[16..],
                                &unread.to_le_bytes(),
                                "original N99 agrees with its live cache and selected recipient"
                            );
                            assert_eq!(
                                &actual[16..],
                                &unread.to_le_bytes(),
                                "native N99 retains the original live cache and recipient count"
                            );
                        }
                        if cold && actual[0] == 0 && opcode == 707 {
                            let durable = store.account_snapshot(&owner).unwrap();
                            assert!(
                                durable.globals["AdventureAccounts"][&owner]["AradState"]
                                    .as_str()
                                    .is_some_and(|raw| !raw.is_empty()),
                                "Arad initial notifications follow actual committed state"
                            );
                            let writes: u64 = sql
                                .query_first("SELECT COUNT(*) FROM selection_arad_cold_audit")
                                .unwrap()
                                .unwrap();
                            assert_eq!(writes, 1);
                        }
                        if cold && actual[0] == 0 && matches!(opcode, 1881 | 1969) {
                            let source_next = operations[index + 1..]
                                .iter()
                                .find(|op| op["Kind"] == "checkpoint")
                                .unwrap();
                            let snapshot = store.account_snapshot(&owner).unwrap();
                            compare_cold_arad_packet(
                                opcode,
                                &actual,
                                &expected,
                                &snapshot,
                                source_next,
                                operation["Now"].as_i64().unwrap() / 1000,
                            );
                        } else if login_wait {
                            assert_eq!(
                                actual, expected,
                                "actual source C8 roster/retry frame step{index} frame{n}"
                            );
                        } else {
                            packet_support::compare(
                                actual,
                                &expected,
                                &format!("native selection step{index} frame{n}"),
                            );
                        }
                        compared += 1;
                    }
                }
                if operation["Kind"] == "close-exchange"
                    || ((reconnect
                        || opaque
                        || cold
                        || login_wait
                        || same_role_warm
                        || online_owner
                        || cross_role
                        || pc_reward
                        || stale_family)
                        && request[..3] == [1, 3, 0])
                {
                    if request[..3] == [1, 3, 0] {
                        exits += 1;
                    }
                    let mut end = [0];
                    assert_eq!(
                        stream.read(&mut end).unwrap(),
                        0,
                        "failed Arad save closes native stream after prior frames"
                    );
                    connection = None;
                }
            }
            "owner-swap" => {
                assert!(online_owner && connection.is_some() && suspended_connection.is_some());
                std::mem::swap(&mut connection, &mut suspended_connection);
            }
            "owner-duplicate-close" => {
                assert!(online_owner && suspended_connection.is_some());
                let request = STANDARD
                    .decode(operation["Request"].as_str().unwrap())
                    .unwrap();
                assert_eq!(&request[..3], &[1, 4, 0]);
                let stream = connection.as_mut().unwrap();
                stream.write_all(&request).unwrap();
                let mut byte = [0];
                match stream.read(&mut byte) {
                    Ok(0) => {}
                    Err(error)
                        if matches!(
                            error.kind(),
                            io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
                        ) => {}
                    result => panic!(
                        "competing owner must close without accepting queued traffic: {result:?}"
                    ),
                }
                connection = None;
                selections += 1;
            }
            "owner-checkpoint" => {
                assert!(online_owner);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let physical = &snapshot.characters[0];
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                equal(physical, &expected, "current owner physical row");
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, operation["Globals"]);
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                let docs = Value::Array(docs);
                assert_eq!(docs, operation["Documents"]);
                let label = operation["Label"].as_str().unwrap();
                assert_eq!(operation["Online"], label != "primary-returned-roster");
                if let Some((revision, globals, prior, old_docs)) = &last_owner_checkpoint {
                    if matches!(
                        label,
                        "competing-no-write"
                            | "old-late-and-exit-no-write"
                            | "durable-fresh-relogin"
                    ) {
                        assert_eq!(snapshot.revision, *revision);
                        assert_eq!(&snapshot.globals, globals);
                        assert_eq!(physical, prior);
                        assert_eq!(&docs, old_docs);
                    }
                    if label == "new-owner-assets-claimed" {
                        assert_eq!(
                            physical.state().unwrap()["gold"].as_i64().unwrap(),
                            prior.state().unwrap()["gold"].as_i64().unwrap() + 1234
                        );
                        assert!(snapshot.revision > *revision);
                    }
                }
                last_owner_checkpoint =
                    Some((snapshot.revision, snapshot.globals, physical.clone(), docs));
                checkpoints += 1;
            }
            "stale-mutation" => {
                let variant = stale_variant.unwrap();
                assert_eq!(operation["Variant"].as_u64(), Some(variant as u64));
                let snapshot = store.account_snapshot(&owner).unwrap();
                let old: CharacterRecord =
                    serde_json::from_value(operation["BeforeRow"].clone()).unwrap();
                assert_eq!(snapshot.characters[0], old);
                assert_eq!(
                    snapshot.revision,
                    operation["BeforeRevision"].as_i64().unwrap()
                );
                assert_eq!(snapshot.globals, operation["BeforeGlobals"]);
                let requested: CharacterRecord =
                    serde_json::from_value(operation["Requested"].clone()).unwrap();
                let logical: CharacterRecord =
                    serde_json::from_value(operation["Current"].clone()).unwrap();
                let physical: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let before_fixed = fixed_view_revision(&snapshot, &owner).unwrap();
                assert_eq!(before_fixed, operation["RequestedFixed"].as_i64());
                match variant {
                    0 => {
                        assert_ne!(requested.state_json, logical.state_json);
                        assert_eq!(
                            logical.state().unwrap()["gold"].as_i64().unwrap(),
                            requested.state().unwrap()["gold"].as_i64().unwrap() + 1
                        );
                    }
                    1 => {
                        assert_ne!(requested.state_json, logical.state_json);
                        assert_eq!(requested.state().unwrap(), logical.state().unwrap());
                    }
                    2..=4 => {
                        assert_eq!(requested.state_json, logical.state_json);
                        assert_ne!(requested, logical);
                    }
                    5 | 6 => {
                        assert_eq!(requested.state_json, logical.state_json);
                        assert_ne!(operation["RequestedFixed"], operation["CurrentFixed"]);
                        assert_eq!(old, physical);
                        assert_eq!(
                            operation["Globals"]["AccountFixedMaterials"][&owner]["Counts"][0],
                            if variant == 5 { 1 } else { 0 }
                        );
                    }
                    _ => unreachable!(),
                }
                let revision = operation["Revision"].as_i64().unwrap();
                assert_eq!(
                    revision,
                    snapshot.revision + if variant >= 5 { 2 } else { 1 }
                );
                // Replay only the actual independently committed trusted SQL
                // writer. The live game session keeps its existing Selected
                // and Roster, so the repeat C4 genuinely exercises stale CAS.
                sql.query_drop("START TRANSACTION").unwrap();
                sql.exec_drop("UPDATE cn100_characters SET character_name=:name,snapshot_json=:row WHERE character_id=:id",params!{"name"=>&physical.name,"row"=>serde_json::to_string(&physical).unwrap(),"id"=>physical.id}).unwrap();
                sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>revision,"globals"=>operation["Globals"].to_string()}).unwrap();
                sql.query_drop("COMMIT").unwrap();
                let committed = store.account_snapshot(&owner).unwrap();
                assert_eq!(committed.characters[0], physical);
                assert_eq!(committed.globals, operation["Globals"]);
                assert_eq!(
                    fixed_view_revision(&committed, &owner).unwrap(),
                    operation["CurrentFixed"].as_i64()
                );
                stale_external = Some((old, physical, revision));
                mutations += 1;
            }
            "stale-checkpoint" => {
                let variant = stale_variant.unwrap();
                let snapshot = store.account_snapshot(&owner).unwrap();
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let physical = &snapshot.characters[0];
                equal(physical, &expected, "all stale roster real SQL checkpoint");
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, operation["Globals"]);
                let (old, external, revision) = stale_external.as_ref().unwrap();
                let label = operation["Label"].as_str().unwrap();
                if label == "external-current" {
                    assert_eq!(physical, external);
                    assert_eq!(snapshot.revision, *revision);
                } else if label == "repeat-same-role" {
                    if matches!(variant, 2..=4) {
                        assert_eq!(
                            (&physical.name, physical.level, physical.job),
                            (&old.name, old.level, old.job),
                            "source rest save adopts old Selected header"
                        );
                        assert!(
                            (595..600).contains(
                                &physical.state().unwrap()["town_rest_seconds"]
                                    .as_i64()
                                    .unwrap()
                            )
                        );
                        assert_eq!(snapshot.revision, *revision + 1);
                    } else {
                        assert_eq!(
                            physical, external,
                            "raw or hidden stale cannot accept old rest save"
                        );
                        assert_eq!(physical.state().unwrap()["town_rest_seconds"], 600);
                        assert_eq!(snapshot.revision, *revision);
                    }
                    stale_repeated = Some((physical.clone(), snapshot.revision));
                } else {
                    assert_eq!(label, "fresh-relogin");
                    let (row, revision) = stale_repeated.as_ref().unwrap();
                    assert_eq!(physical, row);
                    assert_eq!(snapshot.revision, *revision);
                }
                let saves:Vec<(i64,String,String)>=sql.query("SELECT revision,globals_json,role_json FROM selection_warm_audit ORDER BY ordinal_value").unwrap();
                let source_saves = operation["WorldSaves"].as_array().unwrap();
                assert_eq!(saves.len(), source_saves.len());
                for ((revision, globals, row), source) in saves.into_iter().zip(source_saves) {
                    assert_eq!(revision, source["Revision"].as_i64().unwrap());
                    assert_eq!(
                        serde_json::from_str::<Value>(&globals).unwrap(),
                        source["Globals"]
                    );
                    equal(
                        &serde_json::from_str::<CharacterRecord>(&row).unwrap(),
                        &serde_json::from_value::<CharacterRecord>(source["Row"].clone()).unwrap(),
                        "actual stale roster old rest save audit",
                    );
                }
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(Value::Array(docs), operation["Documents"]);
                checkpoints += 1;
            }
            "cross-checkpoint" => {
                assert!(cross_role);
                let snapshot = store.account_snapshot(&owner).unwrap();
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, operation["Globals"]);
                let rows: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
                    .unwrap();
                let actual: Vec<CharacterRecord> = rows
                    .iter()
                    .map(|raw| serde_json::from_str(raw).unwrap())
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(operation["Rows"].clone()).unwrap();
                assert_eq!(actual.len(), expected.len());
                for (row, source) in actual.iter().zip(&expected) {
                    equal(row, source, "cross-role all physical rows");
                }
                let roles = &snapshot.characters;
                assert_eq!(roles.len(), 2);
                let label = operation["Label"].as_str().unwrap();
                let active = if label.ends_with('b') {
                    &roles[1]
                } else {
                    &roles[0]
                };
                assert_eq!(operation["Active"].as_u64(), Some(u64::from(active.id)));
                assert_eq!(
                    snapshot.globals["AccountFixedMaterials"],
                    initial_globals["AccountFixedMaterials"]
                );
                assert_eq!(
                    snapshot.globals["AdventureAccounts"][&owner]["AradState"],
                    initial_globals["AdventureAccounts"][&owner]["AradState"]
                );
                let a = roles[0].state().unwrap();
                let b = roles[1].state().unwrap();
                assert_eq!(a["gold"], 100000);
                assert_eq!(b["gold"], 200000);
                assert!(
                    a["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item[1] == 8474)
                );
                assert!(
                    b["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item[1] == 1065)
                );
                assert!(
                    !b["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item[1] == 8474)
                );
                for state in [&a, &b] {
                    assert!(
                        !state["inventory"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|item| item[1] == 3033),
                        "fixed shared pool is not materialized in physical private rows"
                    );
                }
                assert!(
                    a["accepted_quests"] != b["accepted_quests"]
                        || a["completed_quests"] != b["completed_quests"]
                );
                if let Some(prior) = &cross_initial_roles {
                    let original_b = prior[1].state().unwrap();
                    for key in ["accepted_quests", "completed_quests", "skill_switch_cn"] {
                        assert_eq!(
                            b[key], original_b[key],
                            "B must not inherit old A private state"
                        );
                    }
                } else {
                    cross_initial_roles = Some(roles.clone());
                }
                if label == "a-saved-then-b" {
                    assert!((595..600).contains(&a["town_rest_seconds"].as_i64().unwrap()));
                    assert_eq!(b["town_rest_seconds"], 300);
                } else if label == "a-fault-then-b" {
                    assert_eq!(a["town_rest_seconds"], 600);
                    assert_eq!(b["town_rest_seconds"], 300);
                    assert_eq!(roles[0], cross_initial_roles.as_ref().unwrap()[0]);
                }
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(Value::Array(docs), operation["Documents"]);
                assert_eq!(operation["Documents"], case["DocumentsBefore"]);
                let cached = &operation["Cache"];
                if let Some(prior) = &warm_initial_cache {
                    assert_eq!(cached, prior);
                } else {
                    warm_initial_cache = Some(cached.clone());
                }
                let saves: Vec<(i64,String,String)> = sql.query("SELECT revision,globals_json,role_json FROM selection_warm_audit ORDER BY ordinal_value").unwrap();
                let source_saves = operation["WorldSaves"].as_array().unwrap();
                assert_eq!(saves.len(), source_saves.len());
                for ((revision, globals, row), source) in saves.into_iter().zip(source_saves) {
                    assert_eq!(revision, source["Revision"].as_i64().unwrap());
                    assert_eq!(
                        serde_json::from_str::<Value>(&globals).unwrap(),
                        source["Globals"]
                    );
                    equal(
                        &serde_json::from_str::<CharacterRecord>(&row).unwrap(),
                        &serde_json::from_value::<CharacterRecord>(source["Row"].clone()).unwrap(),
                        "cross-role old A real world audit",
                    );
                }
                checkpoints += 1;
            }
            "warm-audit-on" => {
                assert!(same_role_warm || cross_role || stale_family);
                sql.query_drop("CREATE TABLE selection_warm_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB").unwrap();
                sql.query_drop(format!("CREATE TRIGGER selection_warm_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_warm_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={}",initial_row.id)).unwrap();
            }
            "warm-document" => {
                assert!(same_role_warm && checkpoints == 1);
                let doc = operation["Documents"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|doc| doc["Key"] == "auction-mailbox")
                    .unwrap();
                let before: (i64,String) = sql.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'").unwrap().unwrap();
                let mut payload: Value = serde_json::from_str(&before.1).unwrap();
                let read = payload["Mails"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|mail| mail["Title"] == "选角缓存见证")
                    .unwrap();
                assert_eq!(read["Read"], false);
                read["Read"] = Value::Bool(true);
                assert_eq!(payload, doc["Payload"]);
                let after = doc["Revision"].as_i64().unwrap();
                assert_eq!(before.0 + 1, after);
                sql.exec_drop("UPDATE cn100_documents SET revision=:revision,payload=:payload WHERE document_key='auction-mailbox'",params!{"revision"=>after,"payload"=>payload.to_string()}).unwrap();
            }
            "warm-fault-on" | "warm-fault-off" => {
                assert!(warm_fault || cross_fault);
                if operation["Kind"] == "warm-fault-on" {
                    sql.query_drop(format!("CREATE TRIGGER selection_warm_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual warm unregister rest save rejected'; END IF; END",initial_row.id)).unwrap();
                } else {
                    sql.query_drop("DROP TRIGGER IF EXISTS selection_warm_leave_fault")
                        .unwrap();
                }
            }
            "warm-checkpoint" => {
                assert!(same_role_warm);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let physical = &snapshot.characters[0];
                equal(physical, &expected, "same-role rest physical checkpoint");
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, operation["Globals"]);
                let label = operation["Label"].as_str().unwrap();
                let left = physical.state().unwrap()["town_rest_seconds"]
                    .as_i64()
                    .unwrap();
                if label == "saved-rest" {
                    assert!((595..600).contains(&left));
                    assert_eq!(snapshot.revision, initial_revision + 1);
                } else if label == "first" || label == "rejected-rest" {
                    assert_eq!(left, 600);
                    assert_eq!(snapshot.revision, initial_revision);
                    assert_eq!(physical.state_json, initial_row.state_json);
                }
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(Value::Array(docs.clone()), operation["Documents"]);
                let source_cached = &operation["Cache"];
                let mail = source_cached["Mails"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|mail| mail["Title"] == "选角缓存见证")
                    .unwrap();
                assert_eq!(mail["Read"], false);
                let durable = docs.iter().find(|d| d["Key"] == "auction-mailbox").unwrap()["Payload"]["Mails"].as_array().unwrap().iter().find(|mail| mail["Title"] == "选角缓存见证").unwrap();
                assert_eq!(durable["Read"], label != "first");
                if let Some(prior) = &warm_initial_cache {
                    assert_eq!(source_cached, prior);
                } else {
                    warm_initial_cache = Some(source_cached.clone());
                }
                let saves: Vec<(i64,String,String)> = sql.query("SELECT revision,globals_json,role_json FROM selection_warm_audit ORDER BY ordinal_value").unwrap();
                let source_saves = operation["WorldSaves"].as_array().unwrap();
                assert_eq!(saves.len(), source_saves.len());
                for ((revision, globals, row), source) in saves.into_iter().zip(source_saves) {
                    assert_eq!(revision, source["Revision"].as_i64().unwrap());
                    assert_eq!(
                        serde_json::from_str::<Value>(&globals).unwrap(),
                        source["Globals"]
                    );
                    equal(
                        &serde_json::from_str::<CharacterRecord>(&row).unwrap(),
                        &serde_json::from_value::<CharacterRecord>(source["Row"].clone()).unwrap(),
                        "same-role real world audit",
                    );
                }
                checkpoints += 1;
            }
            "login-race-report" => {
                assert!(login_race);
                let mut a = suspended_connection.take().unwrap();
                let mut b = connection.take().unwrap();
                let bytes_a = STANDARD
                    .decode(operation["RequestA"].as_str().unwrap())
                    .unwrap();
                let bytes_b = STANDARD
                    .decode(operation["RequestB"].as_str().unwrap())
                    .unwrap();
                assert_eq!(
                    bytes_a, bytes_b,
                    "concurrent reports really use the same approved token"
                );
                assert_eq!(&bytes_a[..3], &[1, 73, 2]);
                let barrier = std::sync::Barrier::new(2);
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                        barrier.wait();
                        a.write_all(&bytes_a).unwrap();
                    });
                    scope.spawn(|| {
                        barrier.wait();
                        b.write_all(&bytes_b).unwrap();
                    });
                });
                let first_a = frame(&mut a);
                let first_b = frame(&mut b);
                let accepted = |frame: &[u8]| frame[..3] == [0, 2, 0];
                let accepted_a = accepted(&first_a);
                let accepted_b = accepted(&first_b);
                assert_ne!(
                    accepted_a, accepted_b,
                    "actual same-token competing connections must have exactly one winner"
                );
                assert!(
                    operation["Winner"]
                        .as_u64()
                        .is_some_and(|winner| winner <= 1)
                );
                for (wire, initial, won) in
                    [(&mut a, first_a, accepted_a), (&mut b, first_b, accepted_b)]
                {
                    let expected = operation[if won { "Accepted" } else { "Rejected" }]
                        .as_array()
                        .unwrap();
                    assert_eq!(expected.len(), if won { 7 } else { 3 });
                    assert_eq!(
                        initial,
                        STANDARD.decode(expected[0].as_str().unwrap()).unwrap()
                    );
                    for next in &expected[1..] {
                        assert_eq!(
                            frame(wire),
                            STANDARD.decode(next.as_str().unwrap()).unwrap()
                        );
                    }
                    compared += expected.len();
                }
                // Either real winner is legal. Compare each byte-exact
                // source outcome, then continue on the corresponding owner.
                let (winner, loser) = if accepted_a { (a, b) } else { (b, a) };
                suspended_connection = Some(winner);
                connection = Some(loser);
            }
            "login-wait-silent" => {
                assert!(login_wait);
                // The source and native clocks have both reached a point at
                // which this connection must still be silent. A real socket
                // read timeout validates the absence of any roster/retry.
                let stream = connection.as_mut().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_millis(100)))
                    .unwrap();
                let mut byte = [0];
                let error = stream.peek(&mut byte).unwrap_err();
                assert!(matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ));
                stream
                    .set_read_timeout(Some(Duration::from_secs(30)))
                    .unwrap();
            }
            "login-wait-receive" => {
                assert!(login_wait);
                assert!(operation["OriginalElapsed"].as_i64().unwrap() >= 1400);
                assert!(operation["DuplicateElapsed"].as_i64().unwrap() < 1500);
                let stream = connection.as_mut().unwrap();
                let frames = operation["Responses"].as_array().unwrap();
                assert_eq!(frames.len(), 3);
                for expected in frames {
                    let actual = frame(stream);
                    assert_ne!(
                        &actual[..3],
                        &[0, 2, 0],
                        "unauthenticated roster must not be disclosed"
                    );
                    assert_eq!(actual, STANDARD.decode(expected.as_str().unwrap()).unwrap());
                    compared += 1;
                }
            }
            "login-wait-checkpoint" => {
                assert!(login_wait);
                let snapshot = store.account_snapshot(&owner).unwrap();
                assert_eq!(snapshot.revision, initial_revision);
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                assert_eq!(snapshot.globals, initial_globals);
                assert_eq!(snapshot.globals, operation["Globals"]);
                let rows: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
                    .unwrap();
                let actual: Vec<CharacterRecord> = rows
                    .iter()
                    .map(|raw| serde_json::from_str(raw).unwrap())
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(operation["Rows"].clone()).unwrap();
                assert_eq!(actual, expected);
                let initial: Vec<CharacterRecord> =
                    serde_json::from_value(case["AllCharacters"].clone()).unwrap();
                assert_eq!(actual, initial);
                let accounts: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
                    .unwrap();
                let accounts: Vec<Value> = accounts
                    .iter()
                    .map(|raw| serde_json::from_str(raw).unwrap())
                    .collect();
                assert_eq!(Value::Array(accounts), case["AllAccounts"]);
                let docs: Vec<(String,i64,String)> = sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                assert_eq!(Value::Array(docs), operation["Documents"]);
                assert_eq!(operation["Documents"], case["DocumentsBefore"]);
                checkpoints += 1;
            }
            "cold-audit-on" => {
                assert!(cold);
                sql.query_drop("CREATE TABLE selection_arad_cold_audit (revision BIGINT PRIMARY KEY) ENGINE=InnoDB").unwrap();
                sql.query_drop("CREATE TRIGGER selection_arad_cold_audit_world AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.arad_cold.AradState')) <=> JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState'))) AND CHAR_LENGTH(COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),''))>2 THEN INSERT INTO selection_arad_cold_audit VALUES(NEW.revision); END IF; END").unwrap();
            }
            "cold-restart-host" => {
                assert!(cold && connection.is_none());
                auth.stop();
                game.stop();
                store = Arc::new(database().0);
                (auth, auth_address, game, address) = start_hosts(Arc::clone(&store));
                host_restarts += 1;
            }
            "fault-on" | "fault-off" => {
                assert!(cold);
                if operation["Kind"] == "fault-on" {
                    sql.query_drop("CREATE TRIGGER selection_arad_cold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),'')='' AND CHAR_LENGTH(COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),''))>2 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='reject actual independent cold Arad save'; END IF; END").unwrap();
                } else {
                    sql.query_drop("DROP TRIGGER IF EXISTS selection_arad_cold_fault")
                        .unwrap();
                }
            }
            "checkpoint" => {
                assert!(cold);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let writes: u64 = sql
                    .query_first("SELECT COUNT(*) FROM selection_arad_cold_audit")
                    .unwrap()
                    .unwrap();
                assert_eq!(writes, operation["AradWrites"].as_u64().unwrap());
                assert_eq!(writes, u64::from(operation["Label"] != "failed"));
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                let source_rows: Vec<CharacterRecord> =
                    serde_json::from_value(operation["Rows"].clone()).unwrap();
                for actual in &snapshot.characters {
                    equal(
                        actual,
                        source_rows.iter().find(|row| row.id == actual.id).unwrap(),
                        "cold Arad role durability",
                    );
                }
                let actual = AradAccountState::read_native(
                    snapshot.globals["AdventureAccounts"][&owner]["AradState"].as_str(),
                )
                .unwrap();
                if operation["Label"] == "failed" {
                    assert_eq!(actual, AradAccountState::default());
                    assert_eq!(snapshot.globals, operation["Globals"]);
                } else {
                    let expected = AradAccountState::read_native(
                        operation["Globals"]["AdventureAccounts"][&owner]["AradState"].as_str(),
                    )
                    .unwrap();
                    let now = operation["Now"].as_i64().unwrap() / 1000;
                    validate_cold_arad_random(&actual, now);
                    validate_cold_arad_random(&expected, now);
                    let source_raw = operation["Globals"]["AdventureAccounts"][&owner]["AradState"]
                        .as_str()
                        .unwrap();
                    let actual_raw = snapshot.globals["AdventureAccounts"][&owner]["AradState"]
                        .as_str()
                        .unwrap();
                    if let Some(first) = &first_arad {
                        assert_eq!(
                            source_raw,
                            first_source_raw.as_deref().unwrap(),
                            "source no reroll after new selected/re-login"
                        );
                        assert_eq!(
                            actual_raw,
                            first_actual_raw.as_deref().unwrap(),
                            "Rust persisted AradState raw exact after fresh host"
                        );
                        assert_eq!(
                            &actual, first,
                            "switch character must retain same durable Arad state"
                        );
                    } else {
                        first_arad = Some(actual.clone());
                        first_source_raw = Some(source_raw.to_owned());
                        first_actual_raw = Some(actual_raw.to_owned());
                    }
                    let mut g = snapshot.globals.clone();
                    let mut e = operation["Globals"].clone();
                    g["AdventureAccounts"][&owner]["AradState"] =
                        serde_json::to_value(canonical_arad(actual)).unwrap();
                    e["AdventureAccounts"][&owner]["AradState"] =
                        serde_json::to_value(canonical_arad(expected)).unwrap();
                    assert_eq!(g, e, "all deterministic world fields retained");
                }
                checkpoints += 1;
            }
            "suspend-connection" => {
                assert!((landing || login_wait || online_owner) && suspended_connection.is_none());
                suspended_connection = Some(connection.take().unwrap());
            }
            "resume-connection" => {
                assert!(landing || login_wait || online_owner);
                connection = Some(suspended_connection.take().unwrap());
            }
            "pc-fault-on" | "pc-fault-off" => {
                assert!(pc_reward);
                if operation["Kind"] == "pc-fault-on" {
                    sql.query_drop("CREATE TRIGGER pc_reward_claim_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(OLD.globals_json,'$.PcRoomClaims.pc_reward_fixture') <=> JSON_EXTRACT(NEW.globals_json,'$.PcRoomClaims.pc_reward_fixture')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual PC reward account receipt rejected'; END IF; END").unwrap();
                } else {
                    sql.query_drop("DROP TRIGGER IF EXISTS pc_reward_claim_fault")
                        .unwrap();
                }
            }
            "pc-checkpoint" => {
                assert!(pc_reward);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(operation["Rows"].clone()).unwrap();
                let label = operation["Label"].as_str().unwrap();
                for actual in &snapshot.characters {
                    equal(
                        actual,
                        expected.iter().find(|r| r.id == actual.id).unwrap(),
                        label,
                    );
                }
                assert_eq!(
                    snapshot.revision,
                    operation["Revision"].as_i64().unwrap(),
                    "PC reward {label} source revision"
                );
                assert_eq!(
                    snapshot.globals, operation["Globals"],
                    "PC reward {label} source globals"
                );
                if label.ends_with("no-write") {
                    assert_eq!(
                        snapshot.revision, pc_checkpoint.0,
                        "PC denied claims zero world SQL"
                    );
                    assert_eq!(snapshot.globals, pc_checkpoint.1);
                    assert_eq!(
                        snapshot.characters, pc_checkpoint.2,
                        "PC denied claims preserve actual raw role rows"
                    );
                } else {
                    assert_eq!(
                        snapshot.revision,
                        pc_checkpoint.0 + 1,
                        "PC original receipt and item in one write"
                    );
                }
                pc_checkpoint = (snapshot.revision, snapshot.globals, snapshot.characters);
                checkpoints += 1;
            }
            "opaque-fault-on" | "opaque-fault-off" => {
                assert!(opaque && !opaque_guard);
                if operation["Kind"] == "opaque-fault-on" {
                    sql.query_drop(format!("CREATE TRIGGER selection_opaque_fatigue_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue_day')<>JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue_day') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual opaque extension fatigue save rejected'; END IF; END",initial_row.id)).unwrap();
                } else {
                    sql.query_drop("DROP TRIGGER IF EXISTS selection_opaque_fatigue_fault")
                        .unwrap();
                }
            }
            "opaque-checkpoint" => {
                assert!(opaque && !opaque_guard);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let actual = &snapshot.characters[0];
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let label = operation["Label"].as_str().unwrap();
                equal(actual, &expected, label);
                assert_eq!(snapshot.globals, operation["Globals"]);
                assert_eq!(snapshot.revision, operation["Revision"].as_i64().unwrap());
                for key in [
                    "unknown_test",
                    "unknown_escaped",
                    "unknown_bad_type",
                    "last_public_town",
                ] {
                    assert_eq!(
                        actual.state().unwrap()[key],
                        initial_row.state().unwrap()[key],
                        "{label} opaque values exact"
                    );
                }
                if label.ends_with("raw") {
                    assert_eq!(
                        actual.state_json, initial_row.state_json,
                        "{label} zero-save raw bytes"
                    );
                    assert_eq!(expected.state_json, initial_row.state_json);
                    assert_eq!(snapshot.revision, initial_revision);
                } else {
                    assert_ne!(actual.state_json, initial_row.state_json);
                    assert_eq!(snapshot.revision, initial_revision + 1);
                }
                checkpoints += 1;
            }
            "landing-checkpoint" => {
                assert!(landing);
                let snapshot = store.account_snapshot(&owner).unwrap();
                let row: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let physical = snapshot.characters.iter().find(|v| v.id == row.id).unwrap();
                equal(physical, &row, "reconnect landing durable character");
                let label = operation["Label"].as_str().unwrap();
                assert_eq!(
                    snapshot.revision,
                    operation["Revision"].as_i64().unwrap(),
                    "{label} actual revision"
                );
                assert_eq!(
                    snapshot.globals, operation["Globals"],
                    "{label} actual globals"
                );
                if let Some((revision, globals, previous)) = &last_landing_checkpoint {
                    if label.ends_with("no-write") || label == "replay-c36-keeps-login-room" {
                        assert_eq!(snapshot.revision, *revision, "{label} must not save");
                        assert_eq!(&snapshot.globals, globals);
                        equal(
                            physical,
                            previous,
                            "rejected/mismatched/expired handoff cannot mutate role",
                        );
                    }
                    if label == "ordinary3-entered" {
                        assert_eq!(
                            physical.state().unwrap()["fatigue"].as_i64().unwrap() + 1,
                            previous.state().unwrap()["fatigue"].as_i64().unwrap()
                        );
                        assert_eq!(
                            snapshot.revision,
                            *revision + 1,
                            "ordinary3 fatigue debit exactly one write"
                        );
                    }
                }
                last_landing_checkpoint =
                    Some((snapshot.revision, snapshot.globals, physical.clone()));
                checkpoints += 1;
            }
            "mutation" => {
                let expected: CharacterRecord =
                    serde_json::from_value(operation["Row"].clone()).unwrap();
                let snapshot = store.account_snapshot(&owner).unwrap();
                let physical = snapshot
                    .characters
                    .iter()
                    .find(|row| row.id == expected.id)
                    .unwrap();
                equal(physical, &expected, "old raw-equal fixture physical role");
                if opaque_positive {
                    assert_eq!(
                        physical.state_json, expected.state_json,
                        "opaque positive pool retains exact physical raw across external pool change"
                    );
                }
                let mut globals = snapshot.globals;
                let revision = operation["Revision"].as_i64().unwrap();
                assert_eq!(
                    snapshot.revision + 2,
                    revision,
                    "actual external debit and credit"
                );
                // Replay only the original external account pool transition.
                // The selected physical row is intentionally left byte-for-byte
                // untouched, so only the hidden fixed-material revision is stale.
                globals["AccountFixedMaterials"] =
                    operation["Globals"]["AccountFixedMaterials"].clone();
                assert_eq!(globals, operation["Globals"]);
                sql.exec_drop(
                    "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
                    params! {"revision"=>revision,"globals"=>globals.to_string()},
                ).unwrap();
                mutations += 1;
            }
            kind => panic!("unknown stale-positive native operation {kind}"),
        }
    }
    if pc_reward {
        assert_eq!((selections, exits, checkpoints), (4, 2, 9));
        for metadata in case["Metadata"].as_array().unwrap() {
            assert_eq!(metadata["Start"], 65);
            assert_eq!(metadata["End"], 120);
            if metadata["Item"] == 490018656 {
                assert_eq!(metadata["Capacity"], i32::MAX);
                assert_eq!(metadata["Separate"], false);
            } else {
                assert_eq!(metadata["Capacity"], 1);
            }
        }
        drop(connection);
        game.stop();
        auth.stop();
        println!(
            "NATIVE_PC_REWARD_CSHARP_TCP_PASS selections={selections} frames={compared} checkpoints={checkpoints} account-login-once=true role-rent-twice=true full=denied rollback=actual relog=durable unowned=denied"
        );
        return;
    }
    if let Some(variant) = stale_variant {
        assert_eq!((selections, exits, checkpoints, mutations), (3, 2, 3, 1));
        assert!(connection.is_none());
        game.stop();
        auth.stop();
        let snapshot = store.account_snapshot(&owner).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        equal(
            &snapshot.characters[0],
            &expected,
            "all stale final fresh relog",
        );
        assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(snapshot.globals, case["AfterGlobals"]);
        sql.query_drop("DROP TRIGGER IF EXISTS selection_warm_world")
            .unwrap();
        sql.query_drop("DROP TABLE IF EXISTS selection_warm_audit")
            .unwrap();
        println!(
            "NATIVE_SELECTION_STALE_FAMILY_TCP_CSHARP_PASS variant={variant} selections={selections} frames={compared} checkpoints={checkpoints} source-old-roster=true header-vs-raw=true hidden-fixed=true relogin=true"
        );
        return;
    }
    if cross_role {
        assert_eq!((selections, exits, checkpoints, mutations), (4, 2, 4, 0));
        assert!(connection.is_none());
        game.stop();
        auth.stop();
        let snapshot = store.account_snapshot(&owner).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        equal(
            &snapshot.characters[0],
            &expected,
            "cross-role final old A relog",
        );
        assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(snapshot.globals, case["AfterGlobals"]);
        sql.query_drop("DROP TRIGGER IF EXISTS selection_warm_world")
            .unwrap();
        sql.query_drop("DROP TABLE IF EXISTS selection_warm_audit")
            .unwrap();
        println!(
            "NATIVE_SELECTION_CROSS_ROLE_TCP_CSHARP_PASS mode={mode} selections={selections} frames={compared} checkpoints={checkpoints} private-isolated=true shared-pool=true shared-arad=true mailbox-owner-count=true relogin=true"
        );
        return;
    }
    if online_owner {
        assert_eq!((selections, exits, checkpoints, mutations), (4, 3, 8, 0));
        assert!(connection.is_none() && suspended_connection.is_none());
        game.stop();
        auth.stop();
        let snapshot = store.account_snapshot(&owner).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        equal(
            &snapshot.characters[0],
            &expected,
            "unique online owner final relog",
        );
        assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(snapshot.globals, case["AfterGlobals"]);
        println!(
            "NATIVE_SELECTION_ONLINE_OWNER_TCP_CSHARP_PASS selections={selections} frames={compared} checkpoints={checkpoints} competing-queued-denied=true primary-preserved=true legal-new-owner=true old-late-denied=true old-exit-safe=true actual-assets=true actual-mail=true fresh-relogin=true"
        );
        return;
    }
    if same_role_warm {
        assert_eq!((selections, exits, checkpoints, mutations), (3, 2, 3, 0));
        assert!(connection.is_none());
        game.stop();
        auth.stop();
        let snapshot = store.account_snapshot(&owner).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        equal(&snapshot.characters[0], &expected, "same-role final relog");
        assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(snapshot.globals, case["AfterGlobals"]);
        sql.query_drop("DROP TRIGGER IF EXISTS selection_warm_world")
            .unwrap();
        sql.query_drop("DROP TABLE IF EXISTS selection_warm_audit")
            .unwrap();
        println!(
            "NATIVE_SELECTION_SAME_ROLE_WARM_TCP_CSHARP_PASS mode={mode} selections={selections} frames={compared} checkpoints={checkpoints} same-role=true rest-before-ack=true shared-cache=true fresh-connection-relogin=true"
        );
        return;
    }
    if login_race {
        assert_eq!((selections, exits, checkpoints, mutations), (2, 4, 3, 0));
        assert!(connection.is_none() && suspended_connection.is_none());
        game.stop();
        auth.stop();
        println!(
            "NATIVE_SELECTION_LOGIN_REPLAY_RACE_TCP_CSHARP_PASS frames={compared} checkpoints={checkpoints} simultaneous=true winners=1 loser-role-denied=true bound-repeat-silent=true retired-replay-denied=true fresh-auth-required=true no-write=true"
        );
        return;
    }
    if login_wait {
        assert_eq!((selections, exits, checkpoints, mutations), (0, 3, 3, 0));
        assert!(connection.is_none() && suspended_connection.is_none());
        game.stop();
        auth.stop();
        println!(
            "NATIVE_SELECTION_LOGIN_WAIT_TCP_CSHARP_PASS frames={compared} checkpoints={checkpoints} early=true duplicate-original-deadline=true parallel=true timeout-retry=true two-owner-relogin=true no-write=true"
        );
        return;
    }
    if opaque_guard {
        assert_eq!((selections, opaque_rejects), (1, 1));
        drop(connection);
        game.stop();
        auth.stop();
        println!(
            "NATIVE_SELECTION_OPAQUE_RESERVED_GUARD_PASS known-exact-and-computed-refused=true no-write=true"
        );
        return;
    }
    if opaque {
        assert_eq!((selections, exits, checkpoints), (2, 2, 2));
        let snapshot = store.account_snapshot(&owner).unwrap();
        let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
        equal(&snapshot.characters[0], &final_row, "opaque final");
        assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
        assert_eq!(snapshot.globals, case["AfterGlobals"]);
        drop(connection);
        game.stop();
        auth.stop();
        println!(
            "NATIVE_SELECTION_OPAQUE_TCP_CSHARP_PASS mode={mode} frames={compared} checkpoints={checkpoints} actual-http-tcp=true raw-zero-write=true opaque-preserved=true"
        );
        return;
    }
    if cold {
        assert_eq!(
            (selections, mutations, checkpoints, exits, host_restarts),
            (
                if cold_clean { 3 } else { 4 },
                0,
                if cold_clean { 3 } else { 4 },
                2,
                1
            )
        );
        drop(connection);
        game.stop();
        auth.stop();
        sql.query_drop("DROP TRIGGER IF EXISTS selection_arad_cold_audit_world")
            .unwrap();
        sql.query_drop("DROP TABLE IF EXISTS selection_arad_cold_audit")
            .unwrap();
        if cold_clean {
            println!(
                "NATIVE_SELECTION_ARAD_COLD_CLEAN_RELOGIN_TCP_CSHARP_PASS selections={selections} checkpoints={checkpoints} frames={compared} first-C4-success=true fresh-host-relogin=true one-write=true raw-no-reroll=true peers=2"
            );
        } else {
            println!(
                "NATIVE_SELECTION_ARAD_COLD_TCP_CSHARP_PASS selections={selections} checkpoints={checkpoints} frames={compared} actual-http-tcp=true independent-save-failure=true peers=2 fresh-host-relogin=true raw-no-reroll=true"
            );
        }
        return;
    }
    if landing {
        assert_eq!((selections, mutations, exits, checkpoints), (6, 0, 3, 8));
    } else if reconnect {
        assert_eq!((selections, mutations, exits), (3, 0, 2));
    } else {
        assert_eq!((selections, mutations), (2, 1));
    }
    let final_row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
    let snapshot = store.account_snapshot(&owner).unwrap();
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == final_row.id)
        .unwrap();
    equal(physical, &final_row, "stale-positive native final role");
    if opaque_positive {
        assert_eq!(
            physical.state_json, final_row.state_json,
            "opaque positive physical raw remains source-exact"
        );
        let state = physical.state().unwrap();
        let original = initial_row.state().unwrap();
        for key in [
            "unknown_test",
            "unknown_escaped",
            "unknown_bad_type",
            "last_public_town",
        ] {
            assert_eq!(
                state[key], original[key],
                "stale fixed pool cannot change opaque data"
            );
        }
        assert!(
            !state["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item[1] == 3033),
            "fixed pool never materialized in physical row"
        );
    }
    assert_eq!(
        physical.state().unwrap()["town_rest_seconds"],
        if reconnect { 0 } else { 600 }
    );
    assert_eq!(snapshot.globals, case["AfterGlobals"]);
    assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
    drop(connection);
    game.stop();
    auth.stop();
    if opaque_positive {
        println!(
            "NATIVE_SELECTION_OPAQUE_POSITIVE_TCP_CSHARP_PASS selections={selections} mutations={mutations} frames={compared} raw-equal-hidden-stale=true opaque-preserved=true physical-pool-separated=true"
        );
        return;
    }
    if landing {
        println!(
            "NATIVE_SELECTION_RECONNECT_LANDING_TCP_CSHARP_PASS selections={selections} frames={compared} checkpoints={checkpoints} c585=authorized c35=clears-replay c36=area-corrected c16=ordinary3-entry no-write-mismatch-used-expired=true"
        );
        return;
    }
    if reconnect {
        println!(
            "NATIVE_SELECTION_RECONNECT_TCP_CSHARP_PASS selections={selections} frames={compared} ordinary=true authorized-exit=true normal-exit-no-ticket=true"
        );
        return;
    }
    println!(
        "NATIVE_SELECTION_STALE_TCP_CSHARP_PASS selections={selections} mutations={mutations} frames={compared} raw-equal-hidden-stale=no-rest-save actual-http-tcp=true"
    );
}

fn canonical_arad(mut state: AradAccountState) -> AradAccountState {
    state.campaign.limit_region = 0;
    state.campaign.daily_attributes.clear();
    state.campaign.formation.clear();
    state
}
fn validate_cold_arad_random(state: &AradAccountState, now: i64) {
    use dof100_native_host::arad_progress::advance_campaign_observed;
    let entropy = ObservedAradCampaignEntropy {
        limit_region: Some(state.campaign.limit_region),
        daily_attributes: state.campaign.daily_attributes.clone(),
        formation: state.campaign.formation.clone(),
    };
    let validated = advance_campaign_observed(
        &Default::default(),
        dof100_native_host::arad_catalog::AradCatalog::pinned().unwrap(),
        now,
        true,
        &entropy,
    )
    .unwrap();
    assert_eq!(
        state.campaign, validated,
        "every observed random attribute valid in source catalog, deterministic campaign equal"
    );
}
fn compare_cold_arad_packet(
    op: u16,
    actual: &[u8],
    expected: &[u8],
    snapshot: &NativeAccountSnapshot,
    source: &Value,
    now: i64,
) {
    use dof100_native_host::{arad_catalog::AradCatalog, arad_packets::AradOverview};
    let owner = &snapshot.account.id;
    let a = AradAccountState::read_native(
        snapshot.globals["AdventureAccounts"][owner]["AradState"].as_str(),
    )
    .unwrap();
    let e = AradAccountState::read_native(
        source["Globals"]["AdventureAccounts"][owner]["AradState"].as_str(),
    )
    .unwrap();
    validate_cold_arad_random(&a, now);
    validate_cold_arad_random(&e, now);
    assert_eq!(canonical_arad(a.clone()), canonical_arad(e.clone()));
    let catalog = AradCatalog::pinned().unwrap();
    let render = |state: &AradAccountState| {
        let view = AradOverview {
            state,
            characters: &snapshot.characters,
            team_level: 0,
            team_coins: 0,
            today: i32::try_from(
                dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719162,
            )
            .unwrap(),
            region: 0,
        };
        if op == 1881 {
            view.progress(catalog)
        } else {
            view.conquest(catalog)
        }
        .unwrap()
    };
    assert_eq!(
        &expected[16..],
        render(&e),
        "source random-dependent packet exact from its durable state"
    );
    assert_eq!(
        &actual[16..],
        render(&a),
        "Rust random-dependent packet exact from its independently generated durable state"
    );
    let seq = u16::from_le_bytes(expected[11..13].try_into().unwrap());
    let projected = dof100_wire::encode_native_server_packet(
        dof100_wire::MessageKey {
            class: 0,
            opcode: op,
        },
        seq,
        &render(&a),
        false,
    )
    .unwrap();
    assert_eq!(
        actual, projected,
        "full random-dependent packet frame, sequence and checksum"
    );
}
