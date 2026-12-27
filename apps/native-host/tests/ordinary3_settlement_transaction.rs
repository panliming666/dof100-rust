use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::AdventureSession,
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_session::{OrdinaryCommandContext, OrdinarySessionState, OrdinaryStage},
    ordinary3_settlement::{CardDraw, ClearBoosts, OrdinaryCardState},
    ordinary3_settlement_session::{
        SettlementClock, SettlementServiceContext, execute_core_with_random,
    },
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::Read;
#[path = "support/native_world.rs"]
mod native_world;
static UNUSED_PICKUP_RULES: Value = Value::Null;

// Hide every authority table while executing the UI core: this proves absence
// of reads as well as writes, after the caller already obtained its snapshot.
fn hide_authority(db: &mut Conn, hide: bool) {
    let tables = ["world", "accounts", "characters", "documents"];
    let renames = tables
        .iter()
        .map(|name| {
            if hide {
                format!("cn100_{name} TO ordinary_ui_hidden_{name}")
            } else {
                format!("ordinary_ui_hidden_{name} TO cn100_{name}")
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    db.query_drop(format!("RENAME TABLE {renames}")).unwrap();
}
fn database() -> String {
    let name = std::env::var("RUST_ORDINARY_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_ordinary_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
fn store() -> NativeMysqlStore {
    match NativeMysqlStore::initialize_empty(config()) {
        Ok(s) => s,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(e) => panic!("isolated ordinary settlement schema: {e}"),
    }
}
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn physical(db: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = db
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn revision(db: &mut Conn) -> i64 {
    db.query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap()
}
fn seed(db: &mut Conn, account: &AccountRecord, case: &Value) {
    for name in ["ordinary_clear_world_fault", "ordinary_clear_role_fault"] {
        db.query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
            .unwrap();
    }
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        db.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let row: CharacterRecord = serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
    db.exec_drop(
        "INSERT INTO cn100_accounts VALUES(:id,0,:record)",
        params! {"id"=>&account.id,"record"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    db.exec_drop("INSERT INTO cn100_characters VALUES(:id,:owner,:slot,:name,0,:record)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"record"=>serde_json::to_string(&row).unwrap()}).unwrap();
    db.exec_drop(
        "UPDATE cn100_world SET revision=1000,globals_json=:world WHERE singleton=1",
        params! {"world"=>case["BeforeWorld"].to_string()},
    )
    .unwrap();
    if !case["MailboxBefore"].is_null() {
        db.exec_drop(
            "INSERT INTO cn100_documents VALUES('auction-mailbox',1,:doc)",
            params! {"doc"=>case["MailboxBefore"].to_string()},
        )
        .unwrap();
    }
}
fn state(store: &NativeMysqlStore, account: &AccountRecord, case: &Value) -> OrdinarySessionState {
    let snapshot = store.account_snapshot(&account.id).unwrap();
    let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    let now = (case["NowTicks"].as_i64().unwrap() - 621_355_968_000_000_000) / 10_000_000;
    let mut adventure = AdventureSession::from_snapshot(&snapshot, row.id, now).unwrap();
    if let Some(level) = case["Inputs"]["AdventureLevel"].as_u64() {
        adventure.progress.level = level as u8;
    }
    if let Some(mastery) = case["MasteryBefore"].as_u64() {
        adventure.last_mastery_experience = mastery;
    }
    let mut runtime: dof100_native_host::room_loading::RoomRuntime =
        serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
    if let Some(cards) = case["BeforeRuntime"].get("Cards") {
        assert_eq!(cards, &case["CardsBefore"]);
    }
    runtime.cards = serde_json::from_value(case["CardsBefore"].clone()).unwrap();
    OrdinarySessionState {
        snapshot,
        character: row,
        runtime,
        adventure,
        auction: None,
        journey_shown: None,
    }
}
struct Tape {
    calls: Vec<(DrawKind, i64, i64, i64)>,
    at: usize,
}
impl LootRandom for Tape {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let expected = self
            .calls
            .get(self.at)
            .expect("only actual original card draws");
        assert_eq!((kind, min, max), (expected.0, expected.1, expected.2));
        self.at += 1;
        Ok(expected.3)
    }
}
fn tape(meta: &Value, case: &Value) -> Tape {
    let before: OrdinaryCardState = serde_json::from_value(case["CardsBefore"].clone()).unwrap();
    let after: OrdinaryCardState = serde_json::from_value(case["CardsAfter"].clone()).unwrap();
    let mut calls = Vec::new();
    if before.round.is_none() && after.round.is_some() {
        let round = after.round.as_ref().unwrap();
        let draw = CardDraw {
            free: round.rewards[&0],
            paid: round.paid_rewards[&0],
            gold: round.gold[&0],
        };
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let pool = meta["CardPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Level"] == row.level)
            .unwrap()["Items"]
            .as_array()
            .unwrap();
        if before.card_equipment == 0 {
            calls.push((
                DrawKind::NextMax,
                0,
                pool.len() as i64,
                pool.iter()
                    .position(|v| v.as_u64() == Some(u64::from(draw.free)))
                    .unwrap() as i64,
            ));
        }
        calls.push((
            DrawKind::NextMax,
            0,
            pool.len() as i64,
            pool.iter()
                .position(|v| v.as_u64() == Some(u64::from(draw.paid)))
                .unwrap() as i64,
        ));
        calls.push((
            DrawKind::NextRange,
            i64::from(row.level.max(1)) * 170,
            i64::from(row.level.max(1)) * 230 + 1,
            i64::from(draw.gold),
        ));
    }
    Tape { calls, at: 0 }
}
fn ticks(case: &Value) -> Vec<i64> {
    let begin = case["NowTicks"].as_i64().unwrap();
    let end = case["ClockAfterTicks"].as_i64().unwrap();
    assert!((begin..=begin + 600_000_000).contains(&end));
    let mut points = (begin..=end).step_by(10_000).collect::<Vec<_>>();
    if points.last() != Some(&end) {
        points.push(end);
    }
    points
}
fn packets(actual: &[EntryPacket], source: &Value) -> bool {
    let source = source.as_array().unwrap();
    actual.len() == source.len()
        && actual.iter().zip(source).all(|(packet, frame)| {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            let encoded = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            if packet.class == 0 && packet.opcode == 342 {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                flate2::read::ZlibDecoder::new(&encoded[16..])
                    .read_to_end(&mut a)
                    .unwrap();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut b)
                    .unwrap();
                encoded[..3] == frame[..3] && encoded[7..16] == frame[7..16] && a == b
            } else {
                encoded == frame
            }
        })
}
fn command<'a>(body: &'a [u8], case: &Value) -> OrdinaryCommandContext<'a> {
    OrdinaryCommandContext::source_factory_default(
        46,
        body,
        case["Inputs"]["CurrentOwner"].as_bool().unwrap(),
        &UNUSED_PICKUP_RULES,
        (0, 0),
        0,
    )
}

#[test]
#[ignore = "actual original C46 revive-before-save frozen cards EXP and partial failure with real MySQL; Actions only"]
fn actual_csharp_ordinary_three_settlement_staged_sql_revive_publish_and_failure() {
    let source = source();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let families = source["Game"]["OrdinaryThreeSettlementFlow"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 16);
    let meta = &source["Game"]["OrdinaryThreeCardUi"]["Metadata"];
    let store = store();
    let mut db = sql();
    let (mut count, mut failed, mut early, mut saved, mut mixed) = (0, 0, 0, 0, 0);
    let mut dead_case = None;
    for family in families {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 46)
        {
            let expected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let expected_physical: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let command = command(&body, case);
            let input = &case["Inputs"];
            let throws = !case["Exception"].is_null();
            let source_writes =
                case["RevisionAfter"].as_i64().unwrap() - case["RevisionBefore"].as_i64().unwrap();
            assert!(matches!(source_writes, 0 | 1));
            let active = case["BeforeRuntime"]["SettlementStarted"] == true
                && case["BeforeRuntime"]["SettlementPublished"] == false;
            let mut matched = false;
            let mut example = None;
            for tick in ticks(case) {
                seed(&mut db, &account, case);
                let initial = state(&store, &account, case);
                if throws {
                    db.query_drop("CREATE TRIGGER ordinary_clear_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real C46 partial save failure'").unwrap();
                }
                let scope = SettlementServiceContext {
                    command: &command,
                    boosts: ClearBoosts {
                        reward_grade: input["HasRewardGrade"].as_bool().unwrap(),
                        black_diamond: input["BlackDiamond"].as_bool().unwrap(),
                        fruit: input["Fruit"].as_bool().unwrap(),
                        assault: input["Assault"].as_bool().unwrap(),
                        joann: input["Joann"].as_bool().unwrap(),
                    },
                    activities_master_enabled: input["ActivitiesMasterEnabled"].as_bool().unwrap(),
                    guild_present: input["GuildPresent"].as_bool().unwrap(),
                    guild_solo: input["GuildSolo"].as_bool().unwrap(),
                    opal_active: input["OpalActive"].as_bool().unwrap(),
                    remaining_fatigue: input["RemainingFatigue"].as_u64().unwrap() as u16,
                    fatigue_limit: input["FatigueLimit"].as_u64().unwrap() as u16,
                    free_fatigue: false,
                };
                let mut draw = tape(meta, case);
                let mut frames = Vec::new();
                let mut revive = 0;
                let result = execute_core_with_random(
                    &store,
                    initial,
                    &scope,
                    &mut draw,
                    || SettlementClock {
                        now: (tick - 621_355_968_000_000_000) / 10_000_000,
                        ticks: tick,
                    },
                    |event| {
                        if event.stage == OrdinaryStage::SettlementRevive32 {
                            let mut db = sql();
                            assert_eq!(revision(&mut db), 1000);
                            assert_eq!(
                                physical(&mut db, event.state.character.id).state().unwrap(),
                                serde_json::from_value::<CharacterRecord>(
                                    case["PhysicalBeforeRow"].clone()
                                )
                                .unwrap()
                                .state()
                                .unwrap()
                            );
                            assert!(!event.state.runtime.player_dead);
                            assert!(!event.state.runtime.settlement_published);
                            assert_eq!(
                                serde_json::to_value(&event.state.runtime.cards).unwrap(),
                                case["CardsBefore"]
                            );
                            revive += 1;
                        }
                        if event.stage == OrdinaryStage::SettlementAdopted {
                            let mut db = sql();
                            assert_eq!(revision(&mut db), 1000);
                            assert!(event.state.runtime.settlement_published);
                            assert!(event.state.runtime.cards.round.is_some());
                        }
                        frames.extend(event.packets);
                        Ok(())
                    },
                );
                db.query_drop("DROP TRIGGER IF EXISTS ordinary_clear_world_fault")
                    .unwrap();
                let expected_cards: OrdinaryCardState =
                    serde_json::from_value(case["CardsAfter"].clone()).unwrap();
                let mut expected_runtime: dof100_native_host::room_loading::RoomRuntime =
                    serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
                expected_runtime.cards = expected_cards.clone();
                let same = result.close_transport == throws
                    && result.state.character.state().unwrap() == expected.state().unwrap()
                    && physical(&mut db, expected_physical.id).state().unwrap()
                        == expected_physical.state().unwrap()
                    && result.state.runtime == expected_runtime
                    && native_world::normalized(result.state.snapshot.globals.clone())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && native_world::normalized(store.world_globals().unwrap())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && packets(&frames, &case["Frames"])
                    && revision(&mut db) == 1000 + source_writes
                    && result.state.adventure.last_mastery_experience
                        == case["MasteryAfter"].as_u64().unwrap();
                if example.is_none() {
                    example = Some(
                        json!({"selected":result.state.character,"world":result.state.snapshot.globals,"runtime":result.state.runtime,"revision":revision(&mut db),"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"packets":frames.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                    );
                }
                if same {
                    assert_eq!(draw.at, draw.calls.len());
                    if throws {
                        failed += 1;
                        assert!(result.failure.is_some());
                    }
                    if active && !throws {
                        saved += 1;
                    }
                    if revive > 0 {
                        early += 1;
                        dead_case = Some(case);
                    }
                    if case["Row"] != case["PhysicalBeforeRow"] {
                        mixed += 1;
                    }
                    matched = true;
                    break;
                }
            }
            assert!(
                matched,
                "actual C46 SQL service {} expected-selected={} expected-physical={} expected-runtime={} expected-cards={} expected-world={} frames={} candidate={example:?}",
                case["Name"],
                case["SelectedAfter"],
                case["PhysicalAfterRow"],
                case["AfterRuntime"],
                case["CardsAfter"],
                case["AfterWorld"],
                case["Frames"]
            );
            count += 1;
        }
    }
    // Source N32 comes before card RNG and published/frozen state. A failed
    // revive publication must not attempt either the RNG tape or any save.
    let case = dead_case.expect("real dead-at-clear source witness");
    seed(&mut db, &account, case);
    let initial = state(&store, &account, case);
    let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
    let command = command(&body, case);
    let input = &case["Inputs"];
    let scope = SettlementServiceContext {
        command: &command,
        boosts: ClearBoosts {
            reward_grade: input["HasRewardGrade"].as_bool().unwrap(),
            black_diamond: input["BlackDiamond"].as_bool().unwrap(),
            fruit: input["Fruit"].as_bool().unwrap(),
            assault: false,
            joann: false,
        },
        activities_master_enabled: false,
        guild_present: false,
        guild_solo: input["GuildSolo"].as_bool().unwrap(),
        opal_active: false,
        remaining_fatigue: input["RemainingFatigue"].as_u64().unwrap() as u16,
        fatigue_limit: input["FatigueLimit"].as_u64().unwrap() as u16,
        free_fatigue: false,
    };
    let mut draw = tape(meta, case);
    let ticks = case["NowTicks"].as_i64().unwrap();
    let result = execute_core_with_random(
        &store,
        initial,
        &scope,
        &mut draw,
        || SettlementClock {
            now: (ticks - 621_355_968_000_000_000) / 10_000_000,
            ticks,
        },
        |event| {
            if event.stage == OrdinaryStage::SettlementRevive32 {
                assert_eq!(revision(&mut sql()), 1000);
                return Err(StoreError::Unavailable);
            }
            assert!(
                event.packets.is_empty(),
                "failed transport cannot write result frames"
            );
            Ok(())
        },
    );
    assert!(result.close_transport);
    assert!(!result.state.runtime.player_dead);
    assert!(result.state.runtime.settlement_published);
    assert!(result.state.runtime.cards.round.is_some());
    assert_eq!(draw.at, draw.calls.len());
    assert!(draw.at > 0);
    assert_eq!(result.caught.len(), 1);
    assert_eq!(result.caught[0].stage, OrdinaryStage::SettlementRevive32);
    assert_eq!(
        result.failure.unwrap().stage,
        OrdinaryStage::SettlementResult
    );
    assert_eq!(
        physical(&mut db, result.state.character.id)
            .state()
            .unwrap(),
        serde_json::from_value::<CharacterRecord>(case["PhysicalAfterRow"].clone())
            .unwrap()
            .state()
            .unwrap()
    );
    assert_eq!(
        revision(&mut db),
        1000 + case["RevisionAfter"].as_i64().unwrap() - case["RevisionBefore"].as_i64().unwrap()
    );
    assert_eq!((count, failed, early), (32, 1, 1));
    assert!(saved >= 10 && mixed >= 1);
    println!(
        "NATIVE_ORDINARY3_SETTLEMENT_TRANSACTION_PASS cases={count} source-XP-failure={failed} early-revive={early} successful-saves={saved} stale-selected-preserved={mixed} N32-delivery-caught-freeze-and-EXP-before-direct-result-abort=true"
    );
}

#[test]
#[ignore = "actual original C69/C70 UI core with every SQL authority table hidden; Actions only"]
fn actual_csharp_ordinary_three_card_ui_service_requires_no_sql_authority() {
    let source = source();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let data = &source["Game"]["OrdinaryThreeCardUi"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 20);
    let store = store();
    let mut db = sql();
    let (mut deadlines, mut fresh, mut rejected) = (0, 0, 0);
    for case in cases {
        assert_eq!(case["RevisionBefore"], case["RevisionAfter"]);
        assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
        assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
        seed(&mut db, &account, case);
        let initial = state(&store, &account, case);
        let original_selected = initial.character.clone();
        let before = &initial.runtime.cards;
        let expected: OrdinaryCardState =
            serde_json::from_value(case["CardsAfter"].clone()).unwrap();
        let mut tick = case["NowTicks"].as_i64().unwrap();
        if before.round.as_ref().is_none_or(|r| r.deadline_ticks == 0)
            && expected
                .round
                .as_ref()
                .is_some_and(|r| r.deadline_ticks != 0)
        {
            tick = expected.round.as_ref().unwrap().deadline_ticks - 80_000_000;
            assert!(
                (case["NowTicks"].as_i64().unwrap()..=case["ClockAfterTicks"].as_i64().unwrap())
                    .contains(&tick),
                "source deadline installation belongs to the actual command clock window"
            );
            deadlines += 1;
        }
        if before.round.is_none() && expected.round.is_some() {
            fresh += 1;
        }
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let command = OrdinaryCommandContext::source_factory_default(
            case["Opcode"].as_u64().unwrap() as u16,
            &body,
            case["CurrentOwner"].as_bool().unwrap(),
            &UNUSED_PICKUP_RULES,
            (0, 0),
            0,
        );
        let context = SettlementServiceContext {
            command: &command,
            boosts: ClearBoosts {
                reward_grade: false,
                black_diamond: false,
                fruit: false,
                assault: false,
                joann: false,
            },
            activities_master_enabled: false,
            guild_present: false,
            guild_solo: false,
            opal_active: false,
            remaining_fatigue: case["RemainingFatigue"].as_u64().unwrap() as u16,
            fatigue_limit: 0,
            free_fatigue: case["FreeFatigue"].as_bool().unwrap(),
        };
        let mut draw = tape(&data["Metadata"], case);
        let mut frames = Vec::new();
        hide_authority(&mut db, true);
        let result = execute_core_with_random(
            &store,
            initial,
            &context,
            &mut draw,
            || SettlementClock {
                now: (tick - 621_355_968_000_000_000) / 10_000_000,
                ticks: tick,
            },
            |event| {
                assert_eq!(event.stage, OrdinaryStage::CardUi);
                frames.extend(event.packets);
                Ok(())
            },
        );
        // Restore before any assertion so a failing case cannot poison a
        // later exact test sharing this deliberately isolated schema.
        hide_authority(&mut db, false);
        assert!(
            !result.close_transport,
            "{}: {:?}",
            case["Name"], result.failure
        );
        assert_eq!(draw.at, draw.calls.len());
        assert_eq!(result.state.character, original_selected);
        assert_eq!(result.state.runtime.cards, expected, "{}", case["Name"]);
        let mut expected_runtime: dof100_native_host::room_loading::RoomRuntime =
            serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
        expected_runtime.cards = expected;
        assert_eq!(result.state.runtime, expected_runtime, "{}", case["Name"]);
        assert!(packets(&frames, &case["Frames"]), "{}", case["Name"]);
        assert_eq!(revision(&mut db), 1000);
        assert_eq!(
            physical(&mut db, original_selected.id),
            serde_json::from_value::<CharacterRecord>(case["PhysicalAfterRow"].clone()).unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterWorld"]);
        rejected += frames
            .iter()
            .filter(|p| p.class == 1 && p.body == [0, 20, 0])
            .count();
    }
    assert!(deadlines >= 5 && rejected >= 8);
    assert_eq!(fresh, 1);
    println!(
        "NATIVE_ORDINARY3_CARD_UI_SERVICE_TRANSACTION_PASS cases={} deadlines={deadlines} rejected={rejected} fresh-round={fresh} SQL-all-authorities-hidden=true core-only=true",
        cases.len()
    );
}

#[test]
#[ignore = "actual original C46 stream IOException before/after independent experience SQL save; Actions only"]
fn actual_csharp_ordinary_three_settlement_original_transport_failures_keep_prior_commits() {
    let source = source();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["OrdinaryThreeSettlementPublishFailures"]["Cases"]
        .as_array()
        .unwrap();
    let meta = &source["Game"]["OrdinaryThreeCardUi"]["Metadata"];
    assert_eq!(cases.len(), 10);
    let store = store();
    let mut db = sql();
    let (mut caught_revive, mut direct_failure) = (0, 0);
    let mut mastery_boundaries = Vec::new();
    for case in cases {
        assert_eq!(case["TransportException"], "System.IO.IOException");
        assert_eq!(case["FailedWriteAttempts"], 1);
        assert_eq!(case["CoreOnly"], true);
        let failed = case["FailedPublishOpcode"].as_u64().unwrap() as u16;
        let writes =
            case["RevisionAfter"].as_i64().unwrap() - case["RevisionBefore"].as_i64().unwrap();
        assert_eq!(writes, 1);
        assert_eq!(case["TransportFailedAfter"], true);
        assert_eq!(case["StreamWritableAfter"], false);
        let expected: CharacterRecord =
            serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        let expected_physical: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let eligible = case["MasteryEligible"].as_bool().unwrap();
        let fixture_variant = case["Seed"].as_u64().unwrap();
        assert_eq!(eligible, fixture_variant == 5, "{}", case["Name"]);
        if expected.level == 100 {
            mastery_boundaries.push((eligible, failed));
        }
        assert_eq!(case["MasteryAuthorityBefore"], case["MasteryBefore"]);
        if eligible {
            assert_eq!(expected.level, 100);
            assert!(
                case["MasteryAuthorityAfter"].as_u64().unwrap()
                    > case["MasteryAuthorityBefore"].as_u64().unwrap(),
                "an eligible max-level role retains committed mastery at {failed}"
            );
            if failed == 34 {
                assert_eq!(case["MasteryAfter"], case["MasteryBefore"]);
            } else {
                assert_eq!(case["MasteryAfter"], case["MasteryAuthorityAfter"]);
            }
        } else {
            assert_eq!(case["MasteryAuthorityBefore"], 0);
            assert_eq!(case["MasteryAuthorityAfter"], 0);
            assert_eq!(case["MasteryAfter"], 0);
        }
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let command = command(&body, case);
        let input = &case["Inputs"];
        let scope = SettlementServiceContext {
            command: &command,
            boosts: ClearBoosts {
                reward_grade: input["HasRewardGrade"].as_bool().unwrap(),
                black_diamond: input["BlackDiamond"].as_bool().unwrap(),
                fruit: input["Fruit"].as_bool().unwrap(),
                assault: input["Assault"].as_bool().unwrap(),
                joann: input["Joann"].as_bool().unwrap(),
            },
            activities_master_enabled: input["ActivitiesMasterEnabled"].as_bool().unwrap(),
            guild_present: input["GuildPresent"].as_bool().unwrap(),
            guild_solo: input["GuildSolo"].as_bool().unwrap(),
            opal_active: input["OpalActive"].as_bool().unwrap(),
            remaining_fatigue: input["RemainingFatigue"].as_u64().unwrap() as u16,
            fatigue_limit: input["FatigueLimit"].as_u64().unwrap() as u16,
            free_fatigue: false,
        };
        let mut matched = false;
        let mut sample = None;
        for tick in ticks(case) {
            seed(&mut db, &account, case);
            let initial = state(&store, &account, case);
            let mut draw = tape(meta, case);
            let mut frames = Vec::new();
            let mut rejected = 0;
            let result = execute_core_with_random(
                &store,
                initial,
                &scope,
                &mut draw,
                || SettlementClock {
                    now: (tick - 621_355_968_000_000_000) / 10_000_000,
                    ticks: tick,
                },
                |event| {
                    if event
                        .packets
                        .iter()
                        .any(|p| p.class == 0 && p.opcode == failed)
                    {
                        assert_eq!(event.packets.len(), 1);
                        let mut db = sql();
                        assert_eq!(
                            revision(&mut db),
                            if failed == 32 { 1000 } else { 1000 + writes }
                        );
                        rejected += 1;
                        return Err(StoreError::Unavailable);
                    }
                    frames.extend(event.packets);
                    Ok(())
                },
            );
            let mut runtime: dof100_native_host::room_loading::RoomRuntime =
                serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            runtime.cards = serde_json::from_value(case["CardsAfter"].clone()).unwrap();
            let same = result.close_transport
                && rejected == 1
                && result.failure.is_some()
                && result.caught.len() == usize::from(failed == 32)
                && result.state.character.state().unwrap() == expected.state().unwrap()
                && physical(&mut db, expected.id).state().unwrap()
                    == expected_physical.state().unwrap()
                && result.state.runtime == runtime
                && revision(&mut db) == 1000 + writes
                && native_world::normalized(store.world_globals().unwrap())
                    == native_world::normalized(case["AfterWorld"].clone())
                && result.state.adventure.last_mastery_experience
                    == case["MasteryAfter"].as_u64().unwrap()
                && packets(&frames, &case["Frames"]);
            if sample.is_none() {
                sample = Some(
                    json!({"selected":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"packets":frames.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>(),"failure":result.failure.map(|f|format!("{:?}/{:?}",f.stage,f.error))}),
                );
            }
            if same {
                assert_eq!(draw.at, draw.calls.len());
                if failed == 32 {
                    assert!(draw.at > 0);
                    assert_eq!(result.caught[0].stage, OrdinaryStage::SettlementRevive32);
                    assert_eq!(
                        result.failure.unwrap().stage,
                        OrdinaryStage::SettlementResult
                    );
                    caught_revive += 1;
                } else {
                    assert!(result.state.runtime.settlement_published);
                    assert!(result.state.runtime.cards.round.is_some());
                    direct_failure += 1;
                }
                matched = true;
                break;
            }
        }
        assert!(
            matched,
            "original C46 stream fault {} expected={} frames={} sample={sample:?}",
            case["Name"], case["AfterRuntime"], case["Frames"]
        );
    }
    assert_eq!((caught_revive, direct_failure), (1, 9));
    mastery_boundaries.sort_unstable();
    assert_eq!(
        mastery_boundaries,
        vec![
            (false, 34),
            (false, 35),
            (false, 37),
            (true, 34),
            (true, 35),
            (true, 37)
        ]
    );
    println!(
        "NATIVE_ORDINARY3_SETTLEMENT_PUBLISH_TRANSACTION_PASS cases={} caught-revive={caught_revive} direct-failure={direct_failure} all-EXP-saves=10 eligible-and-ineligible-mastery=true original-IOException=true no-rollback-of-prior-save=true",
        cases.len()
    );
}
